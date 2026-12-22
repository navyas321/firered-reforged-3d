"""rooms-lacks cause 3: a room whose FireRed plan does not fit the model's box still stands in that model's own walls, laid along FireRed's, with what
hangs on them at its own size. A made-up model; no game file."""
import json
import os
import types

import import_letsgo_rooms as R
from test_own_room_end import PROTO, Sided, U, box

NAME = "MadeUp_Hall"
PARTS = [("floor01", "floor01", (0, 8, -0.01, 0, 0, 8)), ("wall_n", "north01_a", (0, 8, 0, 3, -0.1, 0)), ("wall_w", "paint01_a", (-0.1, 0, 0, 3, 0, 8)),
         ("wall_e", "paint01_a", (8, 8.1, 0, 3, 0, 8)), ("trim", "frame01_a", (5.0, 5.4, 0.6, 0.9, 0.0, 0.05))]


class Hall(Sided):
    def __init__(self, romfs, key):
        super().__init__(romfs, key)
        self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in PARTS], "materials": [{"name": m, "shader": "s"} for _, m, _ in PARTS]}
        self.shapes = [box(*b) for _, _, b in PARTS]


def test_a_room_that_does_not_fit_stands_in_its_models_own_walls(tmp_path, monkeypatch):
    written = {}

    def record(mdl, texdir, tris, out, centre):
        pts = {(t[0], t[2][0][v]) for t in tris for v in t[1]}
        written[os.path.basename(out)] = [(b, p) for b, p in pts]
        open(out, "wb").close()

    monkeypatch.setattr(R, "Model", Hall)
    monkeypatch.setattr(R, "own_room_named", lambda name: name == NAME)
    monkeypatch.setattr(R, "textures_for", lambda romfs, folder, work: str(tmp_path))
    for none in ("ground_texture", "base_texture", "floor_texture", "water_texture"):
        monkeypatch.setattr(R, none, lambda *a, **k: (None, None))
    monkeypatch.setattr(R, "wall_texture", lambda *a, **k: (None, None, 0.0))
    monkeypatch.setattr(R, "pillar_records", lambda own: [])
    monkeypatch.setattr(R, "write_piece", record)
    monkeypatch.setattr(R.material_anim, "write_piece_sidecar", lambda *a, **k: None)
    monkeypatch.setattr(R, "model_anim_file", lambda *a, **k: None)
    monkeypatch.setattr(R, "see_through", lambda *a, **k: False)
    monkeypatch.setattr(R.gf2glb, "choose", lambda shader, mat, m, a, b: (shader, None))
    monkeypatch.setattr(R.gf2glb, "tex_name", lambda m, mat, shader: mat["name"])
    for _, material, _ in PARTS:
        (tmp_path / (material + ".png")).write_bytes(b"")
    os.makedirs(tmp_path / "romfs" / "bin" / "field" / "model" / "r000")
    os.makedirs(tmp_path / "out" / "rooms")
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        table = json.load(f)
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rooms_data = json.load(f)
    # FireRed's floor is 12 wide where the model's is 8
    world = {"source": NAME, "width": 12, "tiles": ["." * 12] * 8, "cells": [0] * 96, "behaviors": [0] * 96, "metatiles": [0] * 96,
             "tilesets": ["gTileset_Building", "gTileset_GenericBuilding1"], "warps": []}
    run = types.SimpleNamespace(romfs=str(tmp_path / "romfs"), proto=PROTO, rooms_data=rooms_data, plans={NAME: []}, pinned={}, table=table, world={NAME: world},
                                work=str(tmp_path / "work"), dest=str(tmp_path / "out" / "rooms"), folders=["r000"], cache={})
    made = R.make_rooms(run, [{"map": NAME, "building": "house", "letsgo": "r000/room"}], log=lambda *_: None)["rooms"][NAME]
    assert sorted(made["shell"]["sides"]) == ["E", "N", "W"], made["shell"]
    assert not made.get("extras"), made.get("extras")
    north = written[os.path.basename(made["shell"]["sides"]["N"]["path"])]
    run_of = lambda part: (min(p[0] for b, p in north if b == part) / U, max(p[0] for b, p in north if b == part) / U)
    assert run_of(1) == (0.0, 12.0), "the wall runs the length of FireRed's"
    lo, hi = run_of(4)
    assert abs((hi - lo) - 0.4) < 1e-6, "what hangs keeps its size"
    assert abs((lo + hi) / 2 - 5.2 * 1.5) < 1e-6, "and its share along the wall"
