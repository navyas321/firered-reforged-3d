"""rooms-read-b: a made-up room goes to its end with what the reading of the made rooms found wrong: a jar on a wall shelf standing as a floor plant,
a table laid across its run, a run of pots drawn as one, rubble made under another kind's name as one squeezed strip, a run of drums as one column.
A made-up model; no game file."""
import json
import os
import types

from PIL import Image

import import_letsgo_rooms as R
import own_room
import room_cover
from test_own_room_end import NAME, PROTO, U, Study, box

PARTS = [("floor01", "floor01", (0, 10, -0.01, 0, 0, 10)), ("plant01", "plant01_a", (8.1, 8.9, 0, 1.2, 8.1, 8.9)),
         ("plant_jar", "plant02_a", (2.64, 3.36, 1.4, 1.74, 1.0, 1.24)), ("table_01", "table01_a", (0.05, 1.05, 0, 0.7, 4.0, 6.4)),
         ("wall1", "paint01_a", (0, 10, 0, 3, -0.1, 0)), ("wall2", "paint01_a", (-0.1, 0, 0, 3, 0, 10))]


class Read(Study):
    def __init__(self, romfs, key):
        super().__init__(romfs, key)
        self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in PARTS], "textures": [],
                  "materials": [{"name": m, "shader": "s", "maps": []} for _, m, _ in PARTS]}
        self.shapes = [box(*b) for _, _, b in PARTS]

    def triangles(self, bones, drop=()):
        return [(mi, f, Cols(c), [(0.0, 1.0, 0.0)] * len(c[0])) for mi, f, c, _ in super().triangles(bones, drop)]


class Cols(dict):
    """The columns as the importer's real ones: `moved` gives them with other positions."""

    def moved(self, positions):
        return Cols({**self, 0: positions})


def write(mdl, texdir, tris, out, centre):
    pts = [t[2][0][v] for t in tris for v in t[1]]
    lo = tuple((min(p[i] for p in pts) - centre[i]) / U for i in range(3))
    hi = tuple((max(p[i] for p in pts) - centre[i]) / U for i in range(3))
    R._made_parts(out, [("part", (0.5, 0.4, 0.3, 1.0), [(lo, hi)])])


def test_the_room_goes_to_its_end(tmp_path, monkeypatch):
    monkeypatch.setattr(R, "Model", Read)
    monkeypatch.setattr(R, "own_room_named", lambda name: name == NAME)
    monkeypatch.setattr(R, "textures_for", lambda romfs, folder, work: str(tmp_path))
    for none in ("ground_texture", "base_texture", "floor_texture", "water_texture"):
        monkeypatch.setattr(R, none, lambda *a, **k: (None, None))
    monkeypatch.setattr(R, "wall_texture", lambda *a, **k: (None, None, 0.0))
    monkeypatch.setattr(R, "pillar_records", lambda own: [])
    monkeypatch.setattr(R, "write_piece", write)
    monkeypatch.setattr(R.material_anim, "write_piece_sidecar", lambda *a, **k: None)
    monkeypatch.setattr(R, "model_anim_file", lambda *a, **k: None)
    monkeypatch.setattr(R, "see_through", lambda *a, **k: False)
    monkeypatch.setattr(R.gf2glb, "choose", lambda shader, mat, m, a, b: (shader, None))
    monkeypatch.setattr(R.gf2glb, "tex_name", lambda m, mat, shader: "paint")
    Image.new("RGBA", (4, 4), (120, 90, 60, 255)).save(tmp_path / "paint.png")
    os.makedirs(tmp_path / "romfs" / "bin" / "field" / "model" / "r000")
    os.makedirs(tmp_path / "out" / "rooms")
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        table = json.load(f)
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rooms_data = json.load(f)
    rooms_data["made_by_rule"] = rooms_data["made_by_rule"] + [{"map": NAME, "kind": "rock", "how": "rubble"}, {"map": NAME, "kind": "pillar", "how": "drum"}]
    plan = [{"kind": "plant", "cells": [[2, 1], [3, 1], [4, 1]], "size": [3.0, 1.0], "side": "south"},
            {"kind": "table", "cells": [[4, 4], [5, 4], [6, 4], [4, 5], [5, 5], [6, 5]], "size": [3.0, 2.0], "side": "south"},
            {"kind": "rock", "cells": [[9, z] for z in range(1, 6)], "size": [1.0, 5.0], "side": "west"},
            {"kind": "rock", "cells": [[7, 7]], "size": [1.0, 1.0], "side": "west"},
            {"kind": "pillar", "cells": [[1, 7], [1, 8], [1, 9]], "size": [3.0, 1.0], "side": "east"}]
    world = {"source": NAME, "width": 10, "tiles": [".........."] * 10, "cells": [0] * 100, "behaviors": [0] * 100, "metatiles": [0] * 100,
             "tilesets": ["gTileset_Building", "gTileset_GenericBuilding1"], "warps": []}
    run = types.SimpleNamespace(romfs=str(tmp_path / "romfs"), proto=PROTO, rooms_data=rooms_data, plans={NAME: plan}, pinned={}, table=table, world={NAME: world},
                                work=str(tmp_path / "work"), dest=str(tmp_path / "out" / "rooms"), folders=["r000"], cache={})
    pieces = R.make_rooms(run, [{"map": NAME, "building": "house", "letsgo": "r000/room"}], log=lambda *_: None)["rooms"][NAME]["pieces"]
    size_of = lambda kind: {tuple(f["want"]): f for f in pieces[kind]["fitted"]}
    # the floor pot, not the jar on the shelf; one on each of the three cells
    pot = size_of("plant")[(3.0, 1.0)]
    assert pot["source"] == "r000/room:plant01", pot
    assert pot["size"][0] > 2.5 and pot["size"][1] > 1.0, pot
    pts = [v for p in room_cover._glb_prims(str(tmp_path / "out" / "rooms" / os.path.basename(pot["path"])))[2] for t in p[4] for v in t]
    assert all(any(abs(v[0] - x) < 0.5 for x in (-1.0, 0.0, 1.0)) for v in pts) and any(abs(v[0]) < 0.45 for v in pts)
    # the table lies along its three cells
    table_run = size_of("table")[(3.0, 2.0)]
    assert table_run["size"][0] > table_run["size"][2], table_run
    # the rock: a heap for each run, none a strip to be squeezed
    for want, f in size_of("rock").items():
        assert f["size"][0] <= want[0] + 1e-6 and f["size"][2] <= want[1] + 1e-6, (want, f)
    assert sorted(size_of("rock")) == [(1.0, 1.0), (1.0, 5.0)]
    # the drums: low, one on each cell
    drum = size_of("pillar")[(3.0, 1.0)]
    assert drum["size"][1] < 1.1 and drum["size"][0] > 2.3, drum


def test_a_vase_on_a_desk_is_no_potted_plant():
    assert own_room.off_floor("plant", 0.65) and own_room.off_floor("cupboard", 1.3) and own_room.off_floor("walked chair", 0.9)
    assert not own_room.off_floor("plant", 0.05) and not own_room.off_floor("PC", 0.65) and not own_room.off_floor("notice", 1.4)
    stood = []
    outline = lambda xs, zs: ((xs[0] / U, xs[1] / U), (zs[0] / U, zs[1] / U))
    parts = [("flower02", "plant02_a", (5.4, 5.6, 0.65, 0.9, 2.4, 2.6))]

    class Desk(Read):
        def __init__(self):
            super().__init__("", "r000/room")
            self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in parts], "materials": [{"name": m, "shader": "s"} for _, m, _ in parts]}
            self.shapes = [box(*b) for _, _, b in parts]
    got = R.walked_things(Desk(), [(0, None)], outline, ((0, 8), (0, 8)), {(x, z) for x in range(8) for z in range(3, 8)}, {(5, 2)},
                          {"plant": [[(5, 2)]]}, lambda *a: "f.glb", stood, [])
    assert "plant" not in got, (got, stood)


def test_a_thing_is_not_turned_across_its_run():
    assert own_room.turn_to_run(1, 0, (2.38, 1.0), (2.9, 1.9)) == 0      # the cabin's table
    assert own_room.turn_to_run(1, 0, (1.0, 2.38), (2.9, 1.9)) == 1      # already along it
    assert own_room.turn_to_run(1, 1, (1.5, 0.7), (3.9, 0.9)) == 2       # the side's own turn is across too: a quarter further
    assert own_room.turn_to_run(1, 0, (0.9, 0.9), (2.9, 0.9)) == 1       # a square thing keeps the turn its model gives it


def test_rubble_under_another_name_is_made_run_by_run():
    assert R.made_by_run("rubble", "rock") and not R.made_by_run("rubble", "rubble") and R.made_by_run("drum", "pillar")
