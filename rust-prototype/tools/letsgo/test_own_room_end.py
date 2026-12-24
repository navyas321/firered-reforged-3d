"""Design own rooms, T7: a made-up room goes to its end with each run taking its own thing from the room's own model. A made-up model; no game file."""
import json
import os
import sys
import types

import pytest

import import_letsgo_rooms as R
import own_room

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
NAME = "MadeUp_Study"
U = R.UNIT

# name, material, (x0, x1, y0, y1, z0, z1) in cells
PARTS = [("floor01", "floor01", (0, 8, -0.01, 0, 0, 8)), ("desk_01", "desk01_a", (1.05, 2.95, 0, 0.8, 1.05, 1.95)),
         ("fb2558c0fb2558c0", "table01_a", (4.05, 5.95, 0, 0.7, 4.05, 4.95)), ("wall1", "paint01_a", (0, 8, 0, 3, -0.1, 0)),
         ("coats", "cloth01_a", (6.1, 6.9, 0, 1.5, 0.05, 0.6)), ("board_on_wheels", "metal01_a", (2.1, 2.9, 0, 1.5, 6.1, 6.6))]


def box(x0, x1, y0, y1, z0, z1):
    v = [(x * U, y * U, z * U) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return v, [t for a, b, c, d in faces for t in ((a, b, c), (a, c, d))]


class Study(R.Model):
    def __init__(self, romfs, key):
        self.key, self.folder = key, "r000"
        self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in PARTS], "materials": [{"name": m, "shader": "s"} for _, m, _ in PARTS]}
        self.children, self.meshes = {}, {}
        for attr in ("objects", "splits", "grouped", "group_of", "extents", "surfaces", "lump_cache", "near_cache", "cand_cache", "narrow_cache", "made_cache"):
            setattr(self, attr, {})
        self.turned_down, self.narrow_pairs, self.box = [], set(), None
        self.shapes = [box(*b) for _, _, b in PARTS]

    def triangles(self, bones, drop=()):
        out = []
        for b in bones:
            if b in self.objects:
                out += self.objects[b][1]
                continue
            v, faces = self.shapes[b]
            cols = {0: v, 3: [(0.0, 0.0)] * len(v)}
            out += [(b, f, cols, None) for f in faces]
        return out


def write_box(mdl, texdir, tris, out, centre):
    pts = [t[2][0][v] for t in tris for v in t[1]]
    lo = tuple((min(p[i] for p in pts) - centre[i]) / U for i in range(3))
    hi = tuple((max(p[i] for p in pts) - centre[i]) / U for i in range(3))
    R._made_parts(out, [("part", (0.5, 0.4, 0.3, 1.0), [(lo, hi)])])


def test_a_window_that_holds_nothing_of_the_made_piece_is_not_cut(tmp_path, monkeypatch):
    """The Trainer Tower lobby stopped Setup: a run's window was laid where the part's raw faces were most, over faces the made piece drops
    (they float), so the cut held nothing and its extent was the smallest of no points."""
    def shapes(self, bones, drop=()):
        out = Study.plain(self, bones, drop)
        if 1 in bones:      # the desk part carries a far, larger block
            v, faces = box(5.5, 6.5, 0, 0.8, 1.0, 2.0)
            faces = faces * 30      # (far more face than the desk: the window is laid here)
            out += [(1, f, {0: v, 3: [(0.0, 0.0)] * len(v)}, None) for f in faces]
        return [(b, f, cols, nr or [(0.0, 1.0, 0.0)] * len(cols[0])) for b, f, cols, nr in out]      # (a cut reads the normals)
    monkeypatch.setattr(Study, "lump_groups", lambda *a, **k: [], raising=False)      # (one thing, as a pinned part is: no smaller lump stands for it)
    monkeypatch.setattr(Study, "plain", Study.triangles, raising=False)
    monkeypatch.setattr(Study, "triangles", shapes)
    monkeypatch.setattr(R, "without_floating", lambda tris: [t for t in tris if not (t[0] == 1 and min(t[2][0][v][0] for v in t[1]) > 3 * U)])
    made = made_up_room(tmp_path, monkeypatch)
    # the room is made to its end, and no run is fitted from a window that holds nothing of the made part
    assert made["shell"]["floor"]["box"] and not made["pieces"].get("desk", {}).get("fitted")


@pytest.mark.skipif(not os.environ.get("FIRERED_LETSGO_ROMFS"), reason="needs the owner's Let's Go files")
def test_the_trainer_tower_lobby_goes_to_its_end(tmp_path, monkeypatch):
    """The real room's own files through the whole rooms step: it stopped twice with "min() iterable argument is empty", a window cut that
    held none of the thing as made (made of its parts AND its case, its own faces are left out)."""
    monkeypatch.setattr(R, "COLLECT", False)
    monkeypatch.setattr(R, "ONLY", {"TrainerTower_Lobby"})      # (read at import, so the module's own name)
    monkeypatch.setenv("FR3D_IMPORT_WORKERS", "1")
    R.import_rooms(os.environ["FIRERED_LETSGO_ROMFS"], str(tmp_path), log=lambda *_: None)
    with open(tmp_path / "rooms" / "rooms.json", encoding="utf-8") as f:
        assert "TrainerTower_Lobby" in json.load(f)["rooms"]


def test_a_window_is_checked_on_the_parts_that_are_cut(tmp_path, monkeypatch):
    """CI's twin of the lobby: a thing with a case, whose own faces made() leaves out once the case joins it and the faces are tidied as the
    cut tidies them, takes no window on it."""
    real = R.made

    def cased(mdl, bones, *a, **k):
        tris, e, q, d = real(mdl, bones, *a, **k)
        if len(bones) > 1 and tris and R.TIDY[0]:
            tris = [t for t in tris if t[0] != bones[0]]
        return tris and [(t[0], t[1], t[2], [(0.0, 1.0, 0.0)] * len(t[2][0])) for t in tris], e, q, d
    monkeypatch.setattr(R, "made", cased)
    monkeypatch.setattr(R, "whole_count", lambda *a: 12)      # (the made-up model counts no lumps of its case)
    monkeypatch.setattr(Study, "held_by", lambda self, i: 3 if i == 1 else None)
    monkeypatch.setattr(own_room, "fit_to_cells", lambda size, cells, lumps: ("window", ((1.0, 3.0), (1.0, 2.0))))
    plan = [{"kind": "desk", "cells": [[1, 1], [2, 1]], "size": [2.0, 1.0], "side": "south"}]
    made = made_up_room(tmp_path, monkeypatch, plan)
    assert made["shell"]["floor"]["box"]


def made_up_room(tmp_path, monkeypatch, plan=None):
    """The made-up study, made by the importer's own make_rooms."""
    monkeypatch.setattr(R, "Model", Study)
    monkeypatch.setattr(R, "own_room_named", lambda name: name == NAME)
    monkeypatch.setattr(R, "textures_for", lambda romfs, folder, work: str(tmp_path))
    for none in ("ground_texture", "base_texture", "floor_texture", "water_texture"):
        monkeypatch.setattr(R, none, lambda *a, **k: (None, None))
    monkeypatch.setattr(R, "wall_texture", lambda *a, **k: (None, None, 0.0))
    monkeypatch.setattr(R, "pillar_records", lambda own: [])
    monkeypatch.setattr(R, "write_piece", write_box)
    monkeypatch.setattr(R.material_anim, "write_piece_sidecar", lambda *a, **k: None)
    monkeypatch.setattr(R, "model_anim_file", lambda *a, **k: None)
    monkeypatch.setattr(R, "see_through", lambda *a, **k: False)
    monkeypatch.setattr(R.gf2glb, "choose", lambda shader, mat, m, a, b: (shader, None))
    monkeypatch.setattr(R.gf2glb, "tex_name", lambda m, mat, shader: "paint")
    (tmp_path / "paint.png").write_bytes(b"")
    os.makedirs(tmp_path / "romfs" / "bin" / "field" / "model" / "r000")
    os.makedirs(tmp_path / "out" / "rooms")
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        table = json.load(f)
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rooms_data = json.load(f)
    plan = plan or [{"kind": "desk", "cells": [[1, 1], [2, 1]], "size": [2.0, 1.0], "side": "south"},
            {"kind": "table", "cells": [[4, 4], [5, 4]], "size": [2.0, 1.0], "side": "south"}]
    world = {"source": NAME, "width": 8, "tiles": ["........"] * 8, "cells": [0] * 64, "behaviors": [0] * 64, "metatiles": [0] * 64,
             "tilesets": ["gTileset_Building", "gTileset_GenericBuilding1"], "warps": []}
    run = types.SimpleNamespace(romfs=str(tmp_path / "romfs"), proto=PROTO, rooms_data=rooms_data, plans={NAME: plan}, pinned={}, table=table, world={NAME: world},
                                work=str(tmp_path / "work"), dest=str(tmp_path / "out" / "rooms"), folders=["r000"], cache={})
    return R.make_rooms(run, [{"map": NAME, "building": "house", "letsgo": "r000/room"}], log=lambda *_: None)["rooms"][NAME]


def test_a_made_up_room_goes_to_its_end(tmp_path, monkeypatch):
    made = made_up_room(tmp_path, monkeypatch)
    # T8: the floor and the north side are the model's own; a standing thing is drawn only on blocked cells, so here (all walked) none is.
    assert made["shell"]["floor"]["box"] == [[0, 0], [8, 8]] and "N" in made["shell"]["sides"]
    assert not made.get("extras"), made.get("extras")
    pieces = made["pieces"]
    for kind, source, at in (("desk", "desk_01", [1, 1]), ("table", "fb2558c0fb2558c0", [4, 4])):
        entry = pieces[kind]
        assert entry["found"].startswith("own room, the run's own thing"), entry["found"]
        (row,) = entry["fitted"]
        assert (row["at"], row["want"], row["source"]) == (at, [2.0, 1.0], "r000/room:" + source)
        assert os.path.isfile(tmp_path / "out" / "rooms" / os.path.basename(row["path"]))


SIDES = [("floor01", "floor01", (0, 8, -0.01, 0, 0, 8)), ("wall_n", "north01_a", (0, 8, 0, 3, -0.1, 0)),
         ("wall_w", "paint01_a", (-0.1, 0, 0, 3, 0, 8)), ("wall_e", "paint01_a", (8, 8.1, 0, 3, 0, 8))]


class Sided(Study):
    def __init__(self, romfs, key):
        super().__init__(romfs, key)
        self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in SIDES], "materials": [{"name": m, "shader": "s"} for _, m, _ in SIDES]}
        self.shapes = [box(*b) for _, _, b in SIDES]

    def triangles(self, bones, drop=()):
        out = []
        for b in bones:
            v, faces = self.shapes[b]
            cols = {0: v, 3: [((p[0] + p[2]) / U, p[1] / U) for p in v]}
            out += [(b, f, cols, None) for f in faces]
        return out


def test_a_room_with_another_wall_at_the_north_names_it_for_that_side(tmp_path, monkeypatch):
    # BUG-45abca52: a side of the model that wears another picture than the room's wall is named for that side.
    monkeypatch.setattr(R, "Model", Sided)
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
    os.makedirs(tmp_path / "romfs" / "bin" / "field" / "model" / "r000")
    os.makedirs(tmp_path / "out" / "rooms")
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        table = json.load(f)
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        rooms_data = json.load(f)
    world = {"source": NAME, "width": 8, "tiles": ["........"] * 8, "cells": [0] * 64, "behaviors": [0] * 64, "metatiles": [0] * 64,
             "tilesets": ["gTileset_Building", "gTileset_GenericBuilding1"], "warps": []}
    run = types.SimpleNamespace(romfs=str(tmp_path / "romfs"), proto=PROTO, rooms_data=rooms_data, plans={NAME: []}, pinned={}, table=table, world={NAME: world},
                                work=str(tmp_path / "work"), dest=str(tmp_path / "out" / "rooms"), folders=["r000"], cache={})
    made = R.make_rooms(run, [{"map": NAME, "building": "house", "letsgo": "r000/room"}], log=lambda *_: None)["rooms"][NAME]
    assert made["wall"]["texture"].endswith("paint01_a.png")
    assert list(made["wall"]["sides"]) == ["n"] and made["wall"]["sides"]["n"]["texture"].endswith("north01_a.png")
    assert made["wall"]["sides"]["n"]["cells"] > 0


def test_a_standing_part_is_never_drawn_on_a_person(tmp_path, monkeypatch):
    # review-1700 M4: (1, 2) is open and no way leads to it (a counter's back), and a person stands there: nothing of the room's model is set on them.
    monkeypatch.setattr(R, "write_piece", lambda *a, **k: None)
    monkeypatch.setattr(R, "see_through", lambda *a, **k: False)
    monkeypatch.setattr(R.gf2glb, "choose", lambda shader, mat, m, a, b: (shader, None))
    monkeypatch.setattr(R.gf2glb, "tex_name", lambda m, mat, shader: "paint")
    (tmp_path / "paint.png").write_bytes(b"")
    parts = [("floor01", (0, 8, -0.01, 0, 0, 8)), ("wall1", (0, 8, 0, 3, -0.1, 0)), ("machine01", (1.1, 1.9, 0, 1.4, 2.1, 2.9))]

    class Back(Study):
        def __init__(self):
            super().__init__("", "r000/room")
            self.m = {"bones": [{"name": n, "parent": -1} for n, _ in parts], "materials": [{"name": n + "_a", "shader": "s"} for n, _ in parts]}
            self.shapes = [box(*b) for _, b in parts]
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        kinds = json.load(f)["kinds"]
    walkable = {(x, z) for x in range(8) for z in range(1, 8) if z != 3}      # row 3 closes rows 1 and 2 off the way at (4, 7)
    extras = lambda people: R.shell_and_extras(Back(), str(tmp_path), NAME, [], kinds, ((0, 8), (0, 8)), walkable, {(4, 7)}, set(), {}, str(tmp_path), "made_up",
                                               people=people)[1]
    assert [e["source"] for e in extras(set())] == ["r000/room:machine01"]
    assert [e["at"] for e in extras({(1, 2)})] == [[0.5, 2.5]], "slid off the person, onto the wall cell beside (D-1403)"


# review-1700 M2: a run's size is in its side's frame; the thing standing at its place in the room's model is measured in the room's frame. The thing and its
# run on each of the four sides, and a bed two by three: it is turned as the run faces and taken whole, never windowed.
@pytest.mark.parametrize("side, at, turn", [("south", (3, 0.05, 1), 0), ("east", (0.05, 3, 1), 1), ("west", (6.95, 3, 0), 3), ("north", (3, 6.95, 0), 2)])
def test_a_thing_at_its_place_is_measured_in_the_runs_own_frame(side, at, turn):
    x, z, _ = at
    along, deep = 3.0, 1.0      # the run: three along its wall, one deep
    wide = (along, deep) if side in ("south", "north") else (deep, along)

    class Shelf(Study):
        def __init__(self):
            super().__init__("", "r000/room")
            parts = [("floor01", "floor01", (0, 8, -0.01, 0, 0, 8)), ("shelf01", "shelf01_a", (x, x + wide[0] - 0.1, 0, 1.5, z, z + wide[1] - 0.1))]
            self.m = {"bones": [{"name": n, "parent": -1} for n, _, _ in parts], "materials": [{"name": m, "shader": "s"} for _, m, _ in parts]}
            self.shapes = [box(*b) for _, _, b in parts]
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        kinds = json.load(f)["kinds"]
    cells = [[int(x) + i, int(z)] for i in range(3)] if side in ("south", "north") else [[int(x), int(z) + i] for i in range(3)]
    plan = [{"kind": "shelf", "cells": cells, "size": [along, deep], "side": side}]
    picks = R.own_picks(Shelf(), plan, kinds, ((0, 8), (0, 8)), NAME)
    (pick,) = picks["shelf"].values()
    assert (pick["q"] % 4, pick["window"]) == (turn, None), pick


def sides_of(monkeypatch, tmp_path, name=NAME):
    """`shell_and_extras` on a made-up room: a north wall and, against it, a shelf group the room has taken as its own piece (the shelf's faces are its
    child's). Returns the shell and the parts each written file holds."""
    wrote = {}
    monkeypatch.setattr(R, "write_piece", lambda mdl, texdir, tris, out, centre: wrote.setdefault(os.path.basename(out), {t[0] for t in tris}))
    monkeypatch.setattr(R, "see_through", lambda *a, **k: False)
    monkeypatch.setattr(R.gf2glb, "choose", lambda shader, mat, m, a, b: (shader, None))
    monkeypatch.setattr(R.gf2glb, "tex_name", lambda m, mat, shader: "paint")
    (tmp_path / "paint.png").write_bytes(b"")
    parts = [("floor01", -1, (0, 8, -0.01, 0, 0, 8)), ("wall1", -1, (0, 8, 0, 3, -0.1, 0)), ("bm_shelf01", -1, None),
             ("shelf01_base", 2, (2, 4, 0.5, 1.4, -0.05, 0.05))]

    class Grouped(Study):
        def __init__(self):
            super().__init__("", "r000/room")
            self.m = {"bones": [{"name": n, "parent": p} for n, p, _ in parts], "materials": [{"name": n + "_a", "shader": "s"} for n, _, _ in parts]}
            self.children = {2: [3]}
            self.shapes = [box(*b) if b else ([], []) for _, _, b in parts]
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        kinds = json.load(f)["kinds"]
    walked = {(x, z) for x in range(8) for z in range(1, 8)}
    shell, _ = R.shell_and_extras(Grouped(), str(tmp_path), name, [], kinds, ((0, 8), (0, 8)), walked, set(), {2}, {}, str(tmp_path), "made_up")
    return shell, wrote


def test_a_taken_groups_children_are_not_drawn_again_in_a_side(tmp_path, monkeypatch):
    shell, wrote = sides_of(monkeypatch, tmp_path)
    assert "N" in shell["sides"]
    assert 3 not in wrote["made_up_shell_n.glb"], wrote


def test_a_shell_of_sides_alone_carries_its_box(tmp_path, monkeypatch):
    shell, _ = sides_of(monkeypatch, tmp_path, name="MadeUp_Gym")
    assert "N" in shell["sides"] and "floor" not in shell
    assert shell.get("box") == [[0, 0], [8, 8]], shell
