"""counters-as-plain-coloured-boxes: a counter is Let's Go's own, cut into its two ends and a middle: the ends stay, the middle repeats to each run's length, an L
takes a body each way and a counter two cells deep is one body. A made-up room (a straight run, an L, a two deep one) to the end of the rooms step."""
import json
import os
import types

import import_letsgo_rooms as R
import room_cover

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
NAME = "MadeUp_Store"


def made_up_counter(out, w, d, colour=None, **_):
    """Stands for a model's counter: a top and body with a post of its own at each end."""
    return R._made_parts(out, [("body", (0.5, 0.4, 0.3, 1.0), [((-1.0, 0.0, -0.4), (1.0, 0.7, 0.4))]),
                               ("end", (0.1, 0.1, 0.1, 1.0), [((-1.1, 0.0, -0.4), (-1.0, 0.7, 0.4)), ((1.0, 0.0, -0.4), (1.1, 0.7, 0.4))])])


class NoModel:
    folder, m = "r000", {"materials": []}

    def __init__(self, romfs, key):
        self.key = key

    def surface(self, what):
        return None


def made_room(tmp_path, monkeypatch, plan, walked=False, pinned=None, wall=(None, None, 0.0), **room):
    """The rooms step's entry for a made-up room of `plan` whose Let's Go model has no part at all."""
    monkeypatch.setattr(R, "TRIM", [False])      # make_rooms leaves its flags as the last kind set them
    monkeypatch.setattr(R, "TIDY", [False])
    monkeypatch.setattr(R, "Model", NoModel)
    monkeypatch.setattr(R, "textures_for", lambda romfs, folder, work: str(tmp_path))
    for none in ("ground_texture", "base_texture", "floor_texture", "water_texture"):
        monkeypatch.setattr(R, none, lambda *a, **k: (None, None))
    monkeypatch.setattr(R, "wall_texture", lambda *a, **k: wall)
    monkeypatch.setattr(R, "pillar_records", lambda own: [])
    os.makedirs(tmp_path / "romfs" / "bin" / "field" / "model")
    os.makedirs(tmp_path / "out" / "rooms")
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        table = json.load(f)
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rooms_data = json.load(f)
    cells = set() if walked else {tuple(c) for p in plan for c in p["cells"]}
    tiles = ["".join("X" if (x, z) in cells else "." for x in range(12)) for z in range(10)]
    world = {"source": NAME, "tiles": tiles, "cells": [0] * 120, "behaviors": [0] * 120, "metatiles": [0] * 120,
             "tilesets": ["gTileset_Building", "gTileset_GenericBuilding1"], "warps": []}
    stub = types.SimpleNamespace(romfs=str(tmp_path / "romfs"), proto=PROTO, rooms_data=rooms_data, plans={NAME: plan}, pinned=pinned or {}, table=table, world={NAME: world},
                                 work=str(tmp_path / "work"), dest=str(tmp_path / "out" / "rooms"), folders=[], cache={})
    return R.make_rooms(stub, [{"map": NAME, "building": "mart", "letsgo": "r000/room", **room}], log=lambda *_: None)["rooms"][NAME]


def test_every_counter_run_takes_the_counters_own_ends_and_middle(tmp_path, monkeypatch):
    monkeypatch.setattr(R, "made_how", lambda data, name, kind: "counter" if kind == "counter" else None)
    monkeypatch.setitem(R.MAKERS, "counter", made_up_counter)

    def run(cells, size, side="south", group=None):
        return {"kind": "counter", "cells": cells, "size": size, "side": side, **({"group": group} if group else {})}
    plan = [run([[x, 1] for x in range(1, 6)], [4.92, 0.92]),
            run([[x, 4] for x in range(7, 10)], [2.92, 0.92]), run([[7, 5], [7, 6]], [0.92, 1.92]),
            run([[x, z] for x in (1, 2, 3) for z in (7, 8)], [2.92, 1.92])]
    entry = made_room(tmp_path, monkeypatch, plan)
    art = entry["pieces"]["counter"]
    bodies = {tuple(f["want"]): f for f in art["fitted"]}
    assert set(bodies) == {(4.92, 0.92), (2.92, 0.92), (0.92, 1.92), (2.92, 1.92)}
    for want, f in bodies.items():
        path = str(tmp_path / "out" / "rooms" / os.path.basename(f["path"]))
        w, _, d = f["size"]
        assert room_cover.bar_joins(path), ("gaps", want)
        long, across = (w, d) if want[0] >= want[1] else (d, w)
        assert abs(long - max(want)) < 0.01, f
        assert abs(across - (0.8 if min(want) < 1.5 else 1.84)) < 0.02, f
        # its own end stands at both ends of the run, and nowhere between
        tris = [t for p in room_cover._glb_prims(path)[2] if p[1] == "end" for t in p[4]]
        axis = 0 if want[0] >= want[1] else 2
        at = sorted(round(sum(v[axis] for v in t) / 3, 2) for t in tris)
        assert at[0] < -max(want) / 2 + 0.35 and at[-1] > max(want) / 2 - 0.35 and not any(abs(a) < max(want) / 2 - 0.35 for a in at), (want, at)
    assert not [c for c in entry["fill"] if c["kind"] == "counter"], entry["fill"]


def posts_counter(out, w, d, colour=None, **_):
    """A counter no bar cuts from: a post at each end and nothing between them."""
    return R._made_parts(out, [("end", (0.1, 0.1, 0.1, 1.0), [((-1.1, 0.0, -0.4), (-0.8, 0.7, 0.4)), ((0.8, 0.0, -0.4), (1.1, 0.7, 0.4))])])


def test_a_counter_no_bar_cuts_from_is_still_drawn_as_one_bar(tmp_path, monkeypatch):
    monkeypatch.setattr(R, "made_how", lambda data, name, kind: "counter" if kind == "counter" else None)
    monkeypatch.setitem(R.MAKERS, "counter", posts_counter)
    plan = [{"kind": "counter", "cells": [[x, 1] for x in range(1, 6)], "size": [4.92, 0.92], "side": "south"}]
    art = made_room(tmp_path, monkeypatch, plan)["pieces"]["counter"]
    drawn = [f["path"] for f in art.get("fitted", [])] or [art["path"]] + ([art["run"]["path"]] if "run" in art else [])
    for path in drawn:
        assert room_cover.bar_joins(str(tmp_path / "out" / "rooms" / os.path.basename(path))), (path, art)


def test_a_released_room_seen_wrong_takes_the_counter_rule(tmp_path, monkeypatch):
    """A room that keeps what it shipped keeps its counters too, unless it was seen wrong (rooms.json `recount`): then they are cut as every counter is."""
    monkeypatch.setattr(R, "made_how", lambda data, name, kind: "counter" if kind == "counter" else None)
    monkeypatch.setitem(R.MAKERS, "counter", made_up_counter)
    plan = [{"kind": "counter", "cells": [[x, 1] for x in range(1, 6)], "size": [4.92, 0.92], "side": "south"}]
    pinned = {NAME: {"plan": plan, "pieces": {"counter": {"source": "made:counter"}}}}
    kept = made_room(tmp_path / "kept", monkeypatch, plan, pinned=pinned)["pieces"]["counter"]
    assert not kept.get("fitted"), "a released room keeps its counters"
    again = made_room(tmp_path / "again", monkeypatch, plan, pinned=pinned, recount=True)["pieces"]["counter"]
    assert [f["want"] for f in again["fitted"]] == [[4.92, 0.92]]
