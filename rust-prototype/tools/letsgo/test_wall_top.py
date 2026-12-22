"""rooms-wall-top: a made-up room goes to its end with a window taller than the wall (the Celadon and Fuchsia gyms': 2.85 from 0.75 on a 2.8 wall). A made-up
model; no game file."""
import json
import os
import types

from PIL import Image

import import_letsgo_rooms as R
import room_cover
from test_own_room_end import NAME, PROTO, U, Study, box
from test_rooms_read_b import Cols, write

PARTS = [("floor01", "floor01", (0, 8, -0.01, 0, 0, 8)), ("window01", "window01_a", (3.1, 4.9, 0.75, 3.6, 0.0, 0.1))]


class Gym(Study):
    def __init__(self, romfs, key):
        super().__init__(romfs, key)
        self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in PARTS], "textures": [],
                  "materials": [{"name": m, "shader": "s", "maps": []} for _, m, _ in PARTS]}
        self.shapes = [box(*b) for _, _, b in PARTS]

    def triangles(self, bones, drop=()):
        return [(mi, f, Cols(c), [(0.0, 0.0, 1.0)] * len(c[0])) for mi, f, c, _ in super().triangles(bones, drop)]


def test_a_window_taller_than_the_wall_ends_under_its_top(tmp_path, monkeypatch):
    monkeypatch.setattr(R, "Model", Gym)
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
    plan = [{"kind": "window", "cells": [[3, 0], [4, 0]], "size": [2.0, 0.0], "side": "south"}]
    world = {"source": NAME, "width": 8, "tiles": ["........"] * 8, "cells": [0] * 64, "behaviors": [0] * 64, "metatiles": [0] * 64,
             "tilesets": ["gTileset_Building", "gTileset_GenericBuilding1"], "warps": []}
    run = types.SimpleNamespace(romfs=str(tmp_path / "romfs"), proto=PROTO, rooms_data=rooms_data, plans={NAME: plan}, pinned={}, table=table, world={NAME: world},
                                work=str(tmp_path / "work"), dest=str(tmp_path / "out" / "rooms"), folders=["r000"], cache={})
    window = R.make_rooms(run, [{"map": NAME, "building": "house", "letsgo": "r000/room"}], log=lambda *_: None)["rooms"][NAME]["pieces"]["window"]
    pts = [v for p in room_cover._glb_prims(str(tmp_path / "out" / "rooms" / os.path.basename(window["path"])))[2] for t in p[4] for v in t]
    low, high = min(v[1] for v in pts), max(v[1] for v in pts)
    assert high <= 2.75 + 1e-3 and abs(low - 0.75) < 1e-3, (low, high)      # under the wall's top, its sill where it was
    assert window["y"] == [round(low, 3), round(high, 3)] and abs(window["size"][1] - (high - low)) < 1e-3, window
    assert window["size"][0] > 1.7, window      # as wide as it was


def test_a_thing_under_the_top_is_left_alone(tmp_path):
    R._made_parts(str(tmp_path / "a.glb"), [("part", (1, 1, 1, 1), [((-0.5, 0.9, 0.0), (0.5, 2.4, 0.1))])])
    before = (tmp_path / "a.glb").read_bytes()
    assert room_cover.under_the_wall(str(tmp_path / "a.glb")) is None and (tmp_path / "a.glb").read_bytes() == before
