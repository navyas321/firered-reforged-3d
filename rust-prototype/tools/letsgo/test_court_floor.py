"""rooms-people: a made-up room of the League's models goes to its end and walks on its model's own floor, court and all: a model larger than FireRed's room,
its court on a part of its own at the floor's height, laid at true size from the door's axis. A made-up model; no game file."""
import json
import os
import types

import import_letsgo_rooms as R
from test_own_room_end import NAME, PROTO, U, box, write_box
from test_own_room_end import Study

PARTS = [("floor01", "floor01", (0, 16, -0.01, 0, 0, 16)), ("stage65", "stage65", (6, 10, -0.01, 0, 10, 14)), ("wall1", "paint01_a", (0, 16, 0, 3, -0.1, 0))]


LONG = PARTS + [("gate1", "paint01_a", (6, 10, 0, 1, 0, 0.3))]


class Court(Study):
    parts = PARTS

    def __init__(self, romfs, key):
        super().__init__(romfs, key)
        self.folder = "t010champ"
        self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in self.parts], "materials": [{"name": m, "shader": "s"} for _, m, _ in self.parts]}
        self.shapes = [box(*b) for _, _, b in self.parts]


def court_as_laid(tmp_path, monkeypatch, parts, height, warps):
    laid = {}

    def write(mdl, texdir, tris, out, centre):
        laid[os.path.basename(out)] = [(t[0], [tuple((t[2][0][v][i] - centre[i]) / U for i in range(3)) for v in t[1]]) for t in tris]
        write_box(mdl, texdir, tris, out, centre)

    monkeypatch.setattr(Court, "parts", parts)
    monkeypatch.setattr(R, "Model", Court)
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
    (tmp_path / "paint.png").write_bytes(b"")
    os.makedirs(tmp_path / "romfs" / "bin" / "field" / "model" / "t010champ")
    os.makedirs(tmp_path / "out" / "rooms")
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        table = json.load(f)
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rooms_data = json.load(f)
    none = [0] * (8 * height)
    world = {"source": NAME, "width": 8, "tiles": ["........"] * height, "cells": none, "behaviors": none, "metatiles": none,
             "tilesets": ["gTileset_Building", "gTileset_GenericBuilding1"], "warps": warps}
    run = types.SimpleNamespace(romfs=str(tmp_path / "romfs"), proto=PROTO, rooms_data=rooms_data, plans={NAME: []}, pinned={}, table=table, world={NAME: world},
                                work=str(tmp_path / "work"), dest=str(tmp_path / "out" / "rooms"), folders=["t010champ"], cache={})
    entry = R.make_rooms(run, [{"map": NAME, "building": "house", "letsgo": "t010champ/room"}], log=lambda *_: None)["rooms"][NAME]
    assert "floor" in entry.get("shell", {}), "a plain floor over the model's court"
    floor = laid[os.path.basename(entry["shell"]["floor"]["path"])]
    court = [v for part, tri in floor if part == 1 for v in tri]
    assert court, "the court is not on the laid floor"
    xs, zs = [v[0] for v in court], [v[2] for v in court]
    return tuple(round(v, 2) for v in (min(xs), max(xs), min(zs), max(zs)))


def test_a_league_room_walks_on_its_models_own_floor(tmp_path, monkeypatch):
    # the model's middle on FireRed's middle, as far from the near (south) wall as in the model: cells 2 to 6 of the 8, about its middle
    assert court_as_laid(tmp_path, monkeypatch, PARTS, 8, []) == (-2.0, 2.0, -2.0, 2.0)


def test_a_court_in_a_room_with_a_long_hall_lies_under_the_way_on(tmp_path, monkeypatch):
    # the way on at (3, 5), the model's gate at its north edge: the court two cells in front of the way, not under the middle of the two ways
    warps = [{"at": [3, 5]}, {"at": [6, 20]}]
    assert court_as_laid(tmp_path, monkeypatch, LONG, 24, warps) == (-2.5, 1.5, 1.0, 5.0)
