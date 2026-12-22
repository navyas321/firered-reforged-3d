"""rooms-sheets: a made-up room goes to its end with a table that stands on walked cells and its flat top as its own thing (781 such tops hung in the air in the
made rooms: the Safari Zone's counters, a house's long table). A made-up model; no game file."""
import json
import os
import types

from PIL import Image

import import_letsgo_rooms as R
import room_cover
from test_own_room_end import NAME, PROTO, U, box
from test_rooms_read_b import write
from test_wall_top import Gym

# a long table's body in the middle of the floor (no cell of FireRed's is its own), its top a sheet well above the body
BODY = ("table_body", "table_body_a", (3.2, 4.8, 0.0, 0.45, 3.2, 4.8))
TOP = ("table_top", "table_top_a", (3.2, 4.8, 0.7, 0.7, 3.2, 4.8))


def made(tmp_path, monkeypatch, parts, blocked=()):
    class Room(Gym):
        def __init__(self, romfs, key):
            super().__init__(romfs, key)
            all_ = [("floor01", "floor01", (0, 8, -0.01, 0, 0, 8))] + list(parts)
            self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in all_], "textures": [], "materials": [{"name": m, "shader": "s", "maps": []} for _, m, _ in all_]}
            self.shapes = [box(*b) for _, _, b in all_]
            for k, (_, _, (x0, x1, y0, y1, z0, z1)) in enumerate(all_):
                if y0 == y1:      # a sheet is one quad
                    self.shapes[k] = ([(x * U, y0 * U, z * U) for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1))], [(0, 2, 1), (0, 3, 2)])

    monkeypatch.setattr(R, "Model", Room)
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
    rooms_data["corrections"] = [{"map": NAME, "at": list(c), "kind": "wall"} for c in blocked]
    tiles, cells = [list("." * 8) for _ in range(8)], [0] * 64
    for x, z in blocked:
        tiles[z][x], cells[z * 8 + x] = "X", 0x0400
    world = {"source": NAME, "width": 8, "tiles": ["".join(t) for t in tiles], "cells": cells, "behaviors": [0] * 64, "metatiles": [0] * 64,
             "tilesets": ["gTileset_Building", "gTileset_GenericBuilding1"], "warps": [{"at": [0, 7]}]}
    run = types.SimpleNamespace(romfs=str(tmp_path / "romfs"), proto=PROTO, rooms_data=rooms_data, plans={NAME: []}, pinned={}, table=table, world={NAME: world},
                                work=str(tmp_path / "work"), dest=str(tmp_path / "out" / "rooms"), folders=["r000"], cache={})
    entry = R.make_rooms(run, [{"map": NAME, "building": "house", "letsgo": "r000/room"}], log=print)["rooms"][NAME]
    out = []
    for x in entry.get("extras", []):
        pts = [v for p in room_cover._glb_prims(str(tmp_path / "out" / "rooms" / os.path.basename(x["path"])))[2] for t in p[4] for v in t]
        out.append((x["source"].split(":")[-1], x["at"], min(v[1] for v in pts), max(v[1] for v in pts)))
    return out


def test_a_top_goes_with_the_body_that_is_not_drawn(tmp_path, monkeypatch):
    got = made(tmp_path, monkeypatch, [BODY, TOP])      # every cell walked: the body has nowhere to stand (D-1403)
    assert not any(low > 0.3 for _, _, low, _ in got), got      # no top left in the air over the walked cells


def test_a_top_rides_with_the_body_that_moves(tmp_path, monkeypatch):
    got = made(tmp_path, monkeypatch, [BODY, TOP], blocked=[(x, z) for x in (5, 6) for z in (3, 4)])
    assert any(high > 0.69 and at[0] > 4.5 for _, at, _, high in got), got      # the top is drawn over the blocked cells with its body
    assert not any(low > 0.3 and at[0] < 4.5 for _, at, low, _ in got), got      # none of it stays behind in the air
