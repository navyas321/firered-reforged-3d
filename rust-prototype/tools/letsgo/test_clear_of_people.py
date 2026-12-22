"""rooms-people: a made-up room goes to its end with a shelf in its north side that reaches into the cell where a person stands. A made-up model; no game
file."""
import json
import os
import types

import import_letsgo_rooms as R
import room_cover
from test_own_room_end import NAME, PROTO, U, box, write_box
from test_own_room_end import Sided

PARTS = [("floor01", "floor01", (0, 8, -0.01, 0, 0, 8)), ("wall_n", "north01_a", (0, 8, 0, 3, -0.1, 0)), ("wall_w", "paint01_a", (-0.1, 0, 0, 3, 0, 8)),
         ("wall_e", "paint01_a", (8, 8.1, 0, 3, 0, 8))]
SHELF = (0, 8, 0, 1.5, 0, 0.45)      # one part with its north wall, as a side is cut: a shelf on it, nearly half a cell deep


class Shelved(Sided):
    def __init__(self, romfs, key):
        super().__init__(romfs, key)
        self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in PARTS], "materials": [{"name": m, "shader": "s"} for _, m, _ in PARTS]}
        self.shapes = [box(*b) for _, _, b in PARTS]
        (v, f), (w, g) = self.shapes[1], box(*SHELF)
        self.shapes[1] = (v + w, f + [tuple(i + len(v) for i in t) for t in g])


def north_side(tmp_path, monkeypatch, npcs):
    monkeypatch.setattr(R, "Model", Shelved)
    monkeypatch.setattr(R, "textures_for", lambda romfs, folder, work: str(tmp_path))
    for none in ("ground_texture", "base_texture", "floor_texture", "water_texture"):
        monkeypatch.setattr(R, none, lambda *a, **k: (None, None))
    monkeypatch.setattr(R, "pillar_records", lambda own: [])
    monkeypatch.setattr(R, "tint_of", lambda *a: None)
    monkeypatch.setattr(R, "fr_wall_tone", lambda *a: None)
    monkeypatch.setattr(R, "wall_by_colour", lambda area, t, *a, **k: t)
    monkeypatch.setattr(R, "write_piece", write_box)
    monkeypatch.setattr(R.material_anim, "write_piece_sidecar", lambda *a, **k: None)
    monkeypatch.setattr(R, "model_anim_file", lambda *a, **k: None)
    monkeypatch.setattr(R, "see_through", lambda *a, **k: False)
    monkeypatch.setattr(R.gf2glb, "choose", lambda shader, mat, m, a, b: (mat["name"], None))
    monkeypatch.setattr(R.gf2glb, "tex_name", lambda m, mat, shader: shader)
    for n in ("north01_a", "paint01_a", "floor01"):
        (tmp_path / (n + ".png")).write_bytes(b"")
    monkeypatch.setattr(R, "repeat_by_size", lambda path, cells: cells)
    os.makedirs(tmp_path / "romfs" / "bin" / "field" / "model" / "r000", exist_ok=True)
    os.makedirs(tmp_path / "out" / "rooms", exist_ok=True)
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        table = json.load(f)
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rooms_data = json.load(f)
    world = {"source": NAME, "width": 8, "tiles": ["........"] * 8, "cells": [0] * 64, "behaviors": [0] * 64, "metatiles": [0] * 64,
             "tilesets": ["gTileset_Building", "gTileset_GenericBuilding1"], "warps": [], "npcs": npcs}
    run = types.SimpleNamespace(romfs=str(tmp_path / "romfs"), proto=PROTO, rooms_data=rooms_data, plans={NAME: []}, pinned={}, table=table, world={NAME: world},
                                work=str(tmp_path / "work"), dest=str(tmp_path / "out" / "rooms"), folders=["r000"], cache={})
    entry = R.make_rooms(run, [{"map": NAME, "building": "house", "letsgo": "r000/room"}], log=lambda *_: None)["rooms"][NAME]
    path = str(tmp_path / "out" / "rooms" / os.path.basename(entry["shell"]["sides"]["N"]["path"]))
    return [v for p in room_cover._glb_prims(path)[2] for t in p[4] for v in t]


def test_a_shelf_goes_back_where_a_person_stands(tmp_path, monkeypatch):
    free = north_side(tmp_path, monkeypatch, [])
    assert max(v[2] for v in free) > -100 and max(v[2] for v in free) - min(v[2] for v in free) > 0.4, "the made-up side holds the shelf"
    held = north_side(tmp_path, monkeypatch, [{"at": [2, 0]}])
    assert max(v[2] for v in held) - min(v[2] for v in held) <= 0.31, (min(v[2] for v in held), max(v[2] for v in held))      # back to the person's cell's edge
