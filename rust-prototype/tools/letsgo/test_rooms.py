"""Tests of the room importer's rules (import_letsgo_rooms.py) and the kind table's data (room-kinds.json, rooms.json).
No game files needed. usage: python tools/letsgo/test_rooms.py"""
import json
import math
import os
import struct
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)


def load(name):
    with open(os.path.join(PROTO, name), encoding="utf-8") as f:
        return json.load(f)


def squeeze_mismatches(rooms):
    """Pieces whose counted squeeze is not what their made size (width, depth, facing south as made) needs on the
    plan's size in the plan's frame: min(1, want / made) on each floor axis. A piece hung on a wall has no depth on the plan (want
    depth 0: the S.S. ANNE's made cabin door and porthole, S1): the game scales a wall piece along its width only, never its depth
    (presentation.rs spawn_room, Class::Wall), so only its width is compared."""
    bad, checked = [], 0
    for name, room in rooms.items():
        for kind, item in room["pieces"].items():
            if "counted" not in item or "whole" in item or "joins" in item or "unbound" in item or "repeat" in item or not item.get("want") or not any(item["want"]):
                continue
            w, d = item["size"][0], item["size"][2]
            need = [min(1.0, item["want"][0] / max(w, 0.01)), min(1.0, item["want"][1] / max(d, 0.01))]
            axes = 1 if item["want"][1] == 0 else 2
            if any(abs(a - b) > 0.02 for a, b in list(zip(need, item["counted"]))[:axes]):
                bad.append((name, kind, item["counted"], [round(v, 3) for v in need]))
            checked += 1
    return bad, checked


def last_import():
    """The rooms of the last room import here (rooms.json of the import), or the test is skipped: ROOMS_MANIFEST, else the
    assets folder of this clone."""
    for path in (os.environ.get("ROOMS_MANIFEST"), os.path.join(PROTO, "assets", "letsgo", "rooms", "rooms.json")):
        if path and os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                return json.load(f)["rooms"]
    raise unittest.SkipTest("no room import here")


def rc19_below_bound(rooms, status):
    """RC-19: the pieces whose worst squeeze is below the bound (0.5; stairs and escalators 0.45) that are not marked unbound (left out) and whose
    room has no status in rooms.json (not built) and was not released (RC-24)."""
    return [(n, k, i.get("worst"), i.get("unbound")) for n, room in rooms.items() for k, i in room["pieces"].items()
            if not status.get(n) and i.get("worst", 1.0) < (0.45 if k.startswith(("stairs", "escalator")) else 0.5) and "unbound" not in i]


def rc19_stairs_below_bound(rooms, status, bound):
    """RC-19 (ii): a staircase of a built, unreleased room that is not marked unbound is squeezed no further than `bound` (an unbound one is
    scaled whole and left out, whatever its number)."""
    return [(n, k) for n, room in rooms.items() for k, i in room["pieces"].items()
            if k.startswith(("stairs", "escalator")) and not status.get(n) and "unbound" not in i and i.get("worst", 1.0) < bound]


class KindTable(unittest.TestCase):
    def test_every_row_exists_and_has_a_class(self):
        t = load("room-kinds.json")
        for row in t["rows"]:
            ts = t["tilesets"][row["tileset"]]
            for i in row["ids"]:
                n = int(i, 16)
                self.assertTrue(ts["first"] <= n < ts["first"] + ts["count"], (row, i))
            self.assertIn(row["kind"], t["kinds"])

    def test_rc5_oaks_lab_chart_is_a_picture(self):
        t = load("room-kinds.json")
        rows = [r for r in t["rows"] if r["tileset"] == "secondary/lab" and "29f" in r["ids"]]
        self.assertEqual([r["kind"] for r in rows], ["picture"])

    def test_no_metatile_has_two_kinds(self):
        seen = {}
        for r in load("room-kinds.json")["rows"]:
            for i in r["ids"]:
                self.assertEqual(seen.setdefault((r["tileset"], i), r["kind"]), r["kind"])

    def test_rooms_name_their_lets_go_room(self):
        for r in load("rooms.json")["rooms"]:
            self.assertRegex(r["letsgo"], r"^[a-z0-9_]+/[a-z0-9_]+$")
            self.assertIn(r["building"], ("house", "center", "mart", "gym", "gate", "other"))

    def test_the_leftover_rooms_name_their_cause_and_their_next_steps(self):
        """0.18.0: a room left as a stand-in for a reason a run must settle is a `todos` entry of rooms.json: what is missing and why (cause),
        what was measured (found) and the steps the room importer's run takes; every map it names is a listed room with a status (or, `built`, one without)."""
        rooms = {r["map"]: r for r in load("rooms.json")["rooms"]}
        ids = set()
        for t in load("rooms.json").get("todos", []):
            self.assertNotIn(t["id"], ids)
            ids.add(t["id"])
            self.assertTrue(t["cause"] and t["found"] and len(t["steps"]) >= 3, t["id"])
            for m in t["maps"]:
                if t.get("built"):      # a built room whose look has a part still to come (the cabins' wall trim)
                    self.assertFalse(rooms[m].get("status"), (t["id"], m))
                else:
                    self.assertTrue(rooms[m].get("status") and not rooms[m].get("released"), (t["id"], m, "a stand-in room with a status"))

    def test_a_cell_named_by_a_corrections_row_has_that_kind_for_a_hand_pick(self):
        """0.20.0 rooms-kanto-rest: a hand-picked piece (a corrections row with `piece`) belongs to the kind of the cell it names, and a cell whose kind a
        corrections row names (the gates' long counters, a metatile the kind table leaves unclear) has that kind, as `kinds_of` reads it."""
        import import_letsgo_rooms as R  # needs the importer's own packages
        fr = dict(tiles=["..", ".."], cells=[0, 0, 0, 0], behaviors=[0, 0, 0, 0x80], tilesets=["a", "b"])
        table = dict(rows=[dict(tileset="a", ids=["000"], kind="floor")])
        fixed = [dict(map="M", at=[1, 0], kind="counter")]
        self.assertEqual(R.fr_kind_at(fr, table, (1, 0)), "floor")
        self.assertEqual(R.fr_kind_at(fr, table, (1, 0), fixed, "M"), "counter")
        self.assertEqual(R.fr_kind_at(fr, table, (0, 0), fixed, "M"), "floor")
        self.assertEqual(R.fr_kind_at(fr, table, (1, 0), fixed, "N"), "floor")
        self.assertEqual(R.fr_kind_at(fr, table, (1, 1)), "counter", "MB_COUNTER (0x80) names a counter whatever the table says")

    def test_the_importers_counter_rule_names_the_real_gate_and_tower_counters(self):
        """MB_COUNTER on the game's real maps (world.json): the importer's `fr_kind_at` names the Route 5 and Route 6 gates' 28 side-counter cells and
        the Trainer Tower Lobby's eight cells `counter` (the cells the rooms.json hand rows used to name), whatever the kind table calls their metatile."""
        import import_letsgo_rooms as R  # needs the importer's own packages
        import game_data
        world = {m["source"]: m for m in json.load(open(game_data.data_file("world.json", PROTO), encoding="utf-8"))["maps"]}
        table = load("room-kinds.json")
        gate = [(x, z) for z in range(2, 9) for x in (2, 6)]
        for name, cells in (("Route5_SouthEntrance", gate), ("Route6_NorthEntrance", gate),
                            ("TrainerTower_Lobby", [(x, z) for z in range(5, 9) for x in (8, 10)])):
            for at in cells:
                self.assertEqual(R.fr_kind_at(world[name], table, at), "counter", (name, at))

    def test_a_scene_room_is_one_whole_model_with_no_pieces(self):
        """0.18.0: a row flagged `scene` is drawn as one whole Let's Go scene (the S.S. Anne's deck): the importer's entry names the
        glb, its place and turn and holds no pieces; the glb's extent is read from its positions."""
        import tempfile
        import gf2glb
        import import_letsgo_rooms as R  # needs the importer's own packages (lz4, Pillow)
        rows = [r for r in load("rooms.json")["rooms"] if r.get("scene")]
        self.assertEqual([r["map"] for r in rows], ["SSAnne_Deck"])
        for r in rows:
            self.assertTrue(r.get("status"), "a scene still shows its stand-in's status until its pictures are read")
        g = gf2glb.GLB()
        pos = [(1.0, 2.0, 3.0), (4.0, 6.0, 9.0), (2.0, 3.0, 5.0)]
        g.j["meshes"].append(dict(name="m", primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)))]))
        g.j["nodes"].append(dict(name="m", mesh=0))
        g.j["scenes"][0]["nodes"] = [0]
        for k in ("textures", "images"):
            if not g.j[k]:
                del g.j[k]
        path = os.path.join(tempfile.mkdtemp(), "x.glb")
        g.save(path)
        self.assertEqual(R.glb_box(path), ([1.0, 2.0, 3.0], [4.0, 6.0, 9.0]))

    def test_the_decks_loose_furniture_is_left_out_of_the_scene(self):
        """S8.3: the scene's table, ship chairs, cafe juice, dish and glass nodes draw no mesh once left out, the deck itself and its handrail stay, and the
        box read back (glb_box) no longer holds the left-out parts."""
        import tempfile
        import gf2glb
        import import_letsgo_rooms as R
        g = gf2glb.GLB()
        shapes = {"deck": [(0.0, 0.0, 0.0), (1000.0, 0.0, 500.0), (500.0, 0.0, 250.0)], "handrail": [(0.0, 0.0, 0.0), (1000.0, 90.0, 0.0), (500.0, 40.0, 0.0)],
                  "table_01": [(2000.0, 0.0, 0.0), (2100.0, 80.0, 100.0), (2050.0, 40.0, 50.0)], "shipchair_a": [(3000.0, 0.0, 0.0), (3050.0, 60.0, 50.0), (3025.0, 30.0, 25.0)]}
        for k, (name, pos) in enumerate(shapes.items()):
            g.j["meshes"].append(dict(name=name, primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)))]))
            g.j["nodes"].append(dict(name=name, mesh=k))
        g.j["scenes"][0]["nodes"] = [0, 1, 2, 3]
        for key in ("textures", "images"):
            if not g.j[key]:
                del g.j[key]
        path = os.path.join(tempfile.mkdtemp(), "deck.glb")
        g.save(path)
        self.assertEqual(R.glb_box(path)[1][0], 3050.0)
        self.assertEqual(sorted(R.leave_out_nodes(path)), ["shipchair_a", "table_01"])
        data = open(path, "rb").read()
        j = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
        self.assertEqual([n["name"] for n in j["nodes"] if "mesh" in n], ["deck", "handrail"])
        self.assertEqual(struct.unpack_from("<I", data, 8)[0], len(data), "the header's length is the file's")
        self.assertEqual(R.glb_box(path)[1][0], 1000.0, "the left-out parts are not in the box")
        self.assertEqual(R.leave_out_nodes(path), [], "a second pass finds nothing")

    def test_the_ships_door_and_porthole_are_made_by_rule(self):
        """S1: a cabin door is about a cell wide and two high with its feet on the floor, a porthole is a small round window (under
        0.7 of a cell across) hung at eye height; both are glbs the importer reads back (glb_box) at the size it says; and the kind
        table names them as made kinds of the wall class, with the ship's door cells off the stairs."""
        import tempfile
        import import_letsgo_rooms as R  # needs the importer's own packages (lz4, Pillow)
        folder = tempfile.mkdtemp()
        for make, kind in ((R.door_piece, "cabin door"), (R.porthole_piece, "porthole")):
            path = os.path.join(folder, kind.replace(" ", "_") + ".glb")
            size, ys = make(path, 1.0, 1.0)
            lo, hi = R.glb_box(path)
            self.assertAlmostEqual(hi[0] - lo[0], size[0], places=2)
            self.assertAlmostEqual(hi[1] - lo[1], size[1], places=2)
            self.assertAlmostEqual(lo[1], ys[0], places=2)
            info = load("room-kinds.json")["kinds"][kind]
            self.assertEqual(info["class"], "wall")
            self.assertEqual(info["made"], "door" if kind == "cabin door" else "porthole")
            if kind == "cabin door":
                self.assertTrue(0.8 < size[0] < 1.1 and 1.8 < size[1] < 2.2 and ys[0] == 0.0, size)
            else:
                self.assertTrue(size[0] < 0.7 and size[1] < 0.7 and 1.2 < ys[0], (size, ys))
        rows = {i: r["kind"] for r in load("room-kinds.json")["rows"] if r["tileset"] == "secondary/ss_anne" for i in r["ids"]}
        self.assertEqual((rows["395"], rows["2ad"], rows["3bf"]), ("floor", "cabin door", "cabin door"))

    def test_the_rooms_pillar_parts_are_recorded_where_the_model_stands_them_and_none_is_made_up(self):
        """room-wall-corner-posts: a made room 800 x 600 units (8 x 6 cells) with a pillar at its near outer corner, one at an inner corner (where a
        counter's wall meets the back wall), a part under a pillar (the same pillar), and a plant that is no pillar."""
        import import_letsgo_rooms as R
        boxes = {0: ((0, 800), (0, 0), (0, 600)),        # the floor
                 1: ((0, 40), (0, 300), (0, 40)),          # pillar01 at the outer corner
                 2: ((300, 340), (0, 300), (200, 240)),    # pillar02 at an inner corner
                 3: ((5, 35), (0, 300), (5, 35)),          # a part under pillar01
                 4: ((100, 150), (0, 120), (100, 150)),    # a plant
                 5: ((0, 30), (0, 200), (0, 30)),          # a part under pillar01 that is no pillar...
                 6: ((2, 20), (0, 100), (2, 20))}          # ...and a part named pillar under it: still the same pillar

        class Fake:
            m = {"bones": [{"name": "floor_01", "parent": -1}, {"name": "pillar01", "parent": -1}, {"name": "pillar02", "parent": -1},
                           {"name": "pillar01_cap", "parent": 1}, {"name": "bm_plant01", "parent": -1},
                           {"name": "bracket", "parent": 1}, {"name": "pillar_inner", "parent": 5}]}
            key = "t006pc01_00"
            box = None

            def surface(self, word):
                return 0 if word == "floor" else None

            def under(self, i):
                return [i] + ([3] if i == 1 else [])

            def extent(self, bones):
                bs = [boxes[b] for b in bones]
                return tuple((min(b[a][0] for b in bs), max(b[a][1] for b in bs)) for a in range(3))
        got = R.pillar_records(Fake())
        self.assertEqual(got, [
            {"part": "pillar01", "at": [0.2, 0.2], "size": [0.4, 3.0, 0.4], "room": [8.0, 6.0]},
            {"part": "pillar02", "at": [3.2, 2.2], "size": [0.4, 3.0, 0.4], "room": [8.0, 6.0]}])
        Fake.m = {"bones": [{"name": "floor_01", "parent": -1}, {"name": "bm_plant01", "parent": -1}]}
        Fake.box = None
        self.assertEqual(R.pillar_records(Fake()), [], "a room whose model has no pillar part records none")
        # a pillar part with no faces stops by name; a model with pillar parts and nothing to count from stops by name
        Fake.m = {"bones": [{"name": "floor_01", "parent": -1}, {"name": "pillar09", "parent": -1}]}
        Fake.box = None
        Fake.extent = lambda self, bones: ((0, 800), (0, 0), (0, 600)) if bones == [0] else None
        with self.assertRaises(SystemExit) as stop:
            R.pillar_records(Fake())
        self.assertIn("pillar09", str(stop.exception))
        Fake.m = {"bones": [{"name": "pillar01", "parent": -1}]}
        Fake.box = ((-1e9, 1e9), (-1e9, 1e9))
        with self.assertRaises(SystemExit) as stop:
            R.pillar_records(Fake())
        self.assertIn("t006pc01_00 has pillar parts but no floor, wall or level face", str(stop.exception))

    def test_the_wall_keeps_a_second_picture_when_it_covers_a_fifth(self):
        """0.18.0 (the cabins' wood frame): wall_texture still returns the one winner; wall_trim returns the runner-up with its
        share, its band above the lowest wall face and its post width, and None under a fifth of the area."""
        import tempfile
        import import_letsgo_rooms as R  # needs the importer's own packages (lz4, Pillow)

        class Fake:
            m = {"bones": [{"parent": -1}], "materials": [{"shader": "paint"}, {"shader": "wood"}]}

            def __init__(self, wood_width):
                self.wood_width = wood_width

            def triangles(self, roots):
                def quad(mi, x0, x1, y0, y1):
                    v = [(x0, y0, 0.0), (x1, y0, 0.0), (x1, y1, 0.0), (x0, y1, 0.0)]
                    uv = [(0.0, 0.0), (x1 - x0, 0.0), (x1 - x0, y1 - y0), (0.0, y1 - y0)]
                    for f in ((0, 1, 2), (0, 2, 3)):
                        yield mi, f, {0: v, 3: uv}, None
                yield from quad(0, 100.0, 800.0 - self.wood_width, 0.0, 300.0)
                yield from quad(1, 0.0, self.wood_width, 50.0, 300.0)
        tex = tempfile.mkdtemp()
        for n in ("paint", "wood"):
            open(os.path.join(tex, n + ".png"), "wb").close()
        saved = R.room_box, R.gf2glb.choose, R.gf2glb.tex_name
        R.room_box = lambda model: ((0.0, 800.0), (0.0, 800.0))
        R.gf2glb.choose = lambda shader, mat, m, a, b: (shader, None)
        R.gf2glb.tex_name = lambda m, mat, shader: shader
        try:
            self.assertEqual(R.wall_texture(Fake(200.0), tex)[0], "paint")
            trim = R.wall_trim(Fake(200.0), tex)
            self.assertEqual(trim["texture"], "wood")
            self.assertEqual(trim["band"], [0.5, 3.0])
            self.assertAlmostEqual(trim["share"], 250 * 200 / (250 * 200 + 500 * 300), places=2)
            self.assertLessEqual(trim["post"], 0.5)
            self.assertIsNone(R.wall_trim(Fake(40.0), tex), "under a fifth of the area: no trim key, the rooms' files do not change")
        finally:
            R.room_box, R.gf2glb.choose, R.gf2glb.tex_name = saved

    def test_a_wall_picture_takes_the_span_lets_go_maps_it_on_along_and_up_apart(self):
        """0.18.0 (the Vermilion Center's striped wall): a wall picture mapped once over a 6-cell wall and 2.5 cells up is
        6 cells to a repeat along and 2.5 up, not one rate for both (the plumb edges' rate read as the along rate showed
        the picture once to the cell: stripes)."""
        import tempfile
        import import_letsgo_rooms as R

        class Fake:
            m = {"bones": [{"parent": -1}], "materials": [{"shader": "paint"}]}

            def triangles(self, roots):
                w, h = 600.0, 250.0
                v = [(0.0, 0.0, 0.0), (w, 0.0, 0.0), (w, h, 0.0), (0.0, h, 0.0)]
                uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
                for f in ((0, 1, 2), (0, 2, 3)):
                    yield 0, f, {0: v, 3: uv}, None
        tex = tempfile.mkdtemp()
        open(os.path.join(tex, "paint.png"), "wb").close()
        saved = R.room_box, R.gf2glb.choose, R.gf2glb.tex_name
        R.room_box = lambda model: ((0.0, 600.0), (0.0, 600.0))
        R.gf2glb.choose = lambda shader, mat, m, a, b: (shader, None)
        R.gf2glb.tex_name = lambda m, mat, shader: shader
        try:
            t, cells, _ = R.wall_texture(Fake(), tex)
            self.assertEqual(t, "paint")
            self.assertEqual(cells, 6.0)
            self.assertAlmostEqual(R.wall_rows(Fake(), tex, "paint"), 2.5)
        finally:
            R.room_box, R.gf2glb.choose, R.gf2glb.tex_name = saved

    def test_a_wall_picture_that_measures_nothing_stops_the_import_by_name_and_one_that_measures_gives_its_rows(self):
        import tempfile
        import import_letsgo_rooms as R

        class Fake:
            m = {"bones": [{"parent": -1}], "materials": [{"shader": "paint"}]}

            def __init__(self, uv):
                self.uv = uv

            def triangles(self, roots):
                v = [(0.0, 0.0, 0.0), (600.0, 0.0, 0.0), (600.0, 250.0, 0.0), (0.0, 250.0, 0.0)]
                for f in ((0, 1, 2), (0, 2, 3)):
                    yield 0, f, ({0: v, 3: self.uv} if self.uv else {0: v}), None
        tex = tempfile.mkdtemp()
        open(os.path.join(tex, "paint.png"), "wb").close()
        saved = R.room_box, R.gf2glb.choose, R.gf2glb.tex_name
        R.room_box = lambda model: ((0.0, 600.0), (0.0, 600.0))
        R.gf2glb.choose = lambda shader, mat, m, a, b: (shader, None)
        R.gf2glb.tex_name = lambda m, mat, shader: shader
        try:
            self.assertAlmostEqual(R.wall_rows_of("Made_Room", Fake([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]), tex, "paint"), 2.5)
            with self.assertRaisesRegex(ValueError, "Made_Room: the wall picture paint has no face that measures its rows"):
                R.wall_rows_of("Made_Room", Fake(None), tex, "paint")
            # a picture mapped to one point (every rate 0) is a measured zero: no repeat to count, named, not a stand-in of one cell
            with self.assertRaisesRegex(ValueError, "the wall picture paint: its repeat has a measured rate of 0.0"):
                R.wall_rows_of("Made_Room", Fake([(0.5, 0.5)] * 4), tex, "paint")
            with self.assertRaisesRegex(ValueError, "no face measured the rate"):
                R.cells_per_repeat({}, "paint")
        finally:
            R.room_box, R.gf2glb.choose, R.gf2glb.tex_name = saved

    def test_face_rates_are_exact_along_and_up_whatever_the_lean_or_the_turn_of_the_picture(self):
        """room-wall-rows-thresholds: a face's picture rate along it and up it is read from its own axes, with no lean cut and no fallback."""
        import import_letsgo_rooms as R
        along, up = R.face_rates((0, 0, 0), (600, 0, 0), (600, 250, 0), (0, 0), (1, 0), (1, 1))
        self.assertAlmostEqual(along, 1 / 600)
        self.assertAlmostEqual(up, 1 / 250)
        # the wall leans back 45 degrees: the same picture spreads over a longer way up
        along, up = R.face_rates((0, 0, 0), (600, 0, 0), (600, 250, 250), (0, 0), (1, 0), (1, 1))
        self.assertAlmostEqual(along, 1 / 600)
        self.assertAlmostEqual(up, 1 / (250 * 2 ** 0.5))
        # the picture turned a quarter: its u runs up the wall and its v along it; the rates stay those of the axes
        along, up = R.face_rates((0, 0, 0), (600, 0, 0), (600, 250, 0), (0, 0), (0, 1), (-1, 1))
        self.assertAlmostEqual(along, 1 / 600)
        self.assertAlmostEqual(up, 1 / 250)
        # a wall turned to face another way gives the same
        along, up = R.face_rates((0, 0, 0), (0, 0, 600), (0, 250, 600), (0, 0), (1, 0), (1, 1))
        self.assertAlmostEqual(along, 1 / 600)
        self.assertAlmostEqual(up, 1 / 250)
        self.assertIsNone(R.face_rates((0, 0, 0), (1, 0, 0), (2, 0, 0), (0, 0), (1, 0), (2, 0)))     # a face with no area
        self.assertIsNone(R.face_rates((0, 0, 0), (600, 0, 0), (600, 0, 600), (0, 0), (1, 0), (1, 1)))     # a floor has no along or up

    def test_no_centre_or_mart_wall_repeats_its_picture_to_the_cell(self):
        """Census over the last room import: every Pokemon Center and Mart wall covers more than two cells to a repeat along
        (Let's Go's own span is 4 to 6), so none shows as a stripe a cell wide."""
        bad = [(n, r["wall"].get("cells")) for n, r in last_import().items()
               if ("PokemonCenter" in n or n.endswith("_Mart")) and r.get("wall") and (r["wall"].get("cells") or 1.0) <= 2.0]
        self.assertEqual(bad, [])

    def test_bl3286_the_museums_pinned_parts_are_whole_pieces_not_lumps_of_a_set(self):
        pins = load("room-plans-released.json")["rooms"]["PewterCity_Museum_1F"]["pieces"]
        for kind in ("counter", "desk", "bookshelf", "display case", "stairs up"):
            self.assertIn(kind, pins)
            self.assertNotIn("#lumps", pins[kind]["source"], (kind, "a loose lump of a set (the boards of 0.10.11's first Museum)"))
            self.assertNotIn("counter_obj", pins[kind]["source"], kind)
            self.assertIn("size", pins[kind], kind)

    def test_rc28_vermilion_unclear_metatiles_are_named_and_the_ship_is_paired_whole(self):
        t = load("room-kinds.json")
        for row in t["rows"]:
            if row["tileset"] in ("secondary/ss_anne", "secondary/vermilion_gym", "secondary/fan_club_daycare"):
                self.assertNotEqual(row["kind"], "unclear", row)
        self.assertEqual(t["kinds"]["electric barrier"].get("made"), "beam")
        # V-3: Let's Go's 25 ship rooms (t006r0302..0326) are each the pair of exactly one of FireRed's ship rooms.
        ship = [r["letsgo"] for r in load("rooms.json")["rooms"] if r["map"].startswith("SSAnne_")]
        self.assertEqual(sorted(ship), sorted("t006r%04d/t006r%04d_00" % (n, n) for n in range(302, 327)))

    CERULEAN = ("CeruleanCity_PokemonCenter_1F", "CeruleanCity_Mart", "CeruleanCity_Gym", "CeruleanCity_BikeShop", "CeruleanCity_House1",
                "CeruleanCity_House2", "CeruleanCity_House3", "CeruleanCity_House4", "CeruleanCity_House5")

    def test_rc27_cerulean_citys_nine_rooms_are_built_pinned_and_each_piece_is_a_whole_part(self):
        listed = {r["map"]: r for r in load("rooms.json")["rooms"]}
        pins = load("room-plans-released.json")["rooms"]
        plans = load("room-plans.json")["rooms"]
        for name in self.CERULEAN:
            self.assertTrue(listed[name].get("released"), name)
            self.assertIn(name, pins)
            self.assertIn(name, plans)
            for kind, item in pins[name]["pieces"].items():
                self.assertNotIn("counter_obj", item["source"], (name, kind))
                self.assertIn("size", item, (name, kind))
        # Misty's pool is the plan's water, so no floor under it is the gym's own (the importer makes no piece of the pool).
        self.assertNotIn("pool", pins["CeruleanCity_Gym"]["pieces"])
        # The Center's one-cell staircase is the named one (a correction row), squeezed no further than the rules allow.
        stairs = pins["CeruleanCity_PokemonCenter_1F"]["pieces"]["escalator up"]
        self.assertIn("floor_stairs_t001r0102", stairs["source"])

    # BL-3286: the Museum's ground floor. Its pieces are pinned parts (room-plans-released.json); with the room import here, each
    # piece's picture is read: no part of a piece without a texture, and the straight things (counter, bookshelf, display case,
    # stairs) have their walls on the room's axes, never turned off them.
    MUSEUM_STRAIGHT = ("counter", "bookshelf", "display case")  # the desk has a curved front and the stairs round rails: both stand square by the plan, checked by picture

    @staticmethod
    def glb_parts(path):
        """[(material has a texture picture, [(area, angle of a standing face from the x axis, in degrees)])] of a .glb."""
        import struct
        with open(path, "rb") as f:
            b = f.read()
        n = struct.unpack("<I", b[12:16])[0]
        j = json.loads(b[20:20 + n])
        off = 20 + n
        binlen = struct.unpack("<I", b[off:off + 4])[0]
        blob = b[off + 8:off + 8 + binlen]
        def acc(i):
            a = j["accessors"][i]
            v = j["bufferViews"][a["bufferView"]]
            start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
            size = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[a["type"]]
            fmt, width = {5126: ("f", 4), 5123: ("H", 2), 5125: ("I", 4)}[a["componentType"]]
            stride = v.get("byteStride") or size * width
            return [struct.unpack_from("<" + fmt * size, blob, start + k * stride) for k in range(a["count"])]
        out = []
        for mesh in j["meshes"]:
            for prim in mesh["primitives"]:
                mat = j["materials"][prim["material"]] if "material" in prim else {}
                textured = "baseColorTexture" in mat.get("pbrMetallicRoughness", {})
                pos = acc(prim["attributes"]["POSITION"])
                idx = [i[0] for i in acc(prim["indices"])] if "indices" in prim else list(range(len(pos)))
                faces = []
                for t in range(0, len(idx) - 2, 3):
                    p0, p1, p2 = pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]]
                    u = [p1[k] - p0[k] for k in range(3)]
                    v = [p2[k] - p0[k] for k in range(3)]
                    nx, ny, nz = u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]
                    area = math.sqrt(nx * nx + ny * ny + nz * nz) / 2
                    if area > 0 and abs(ny) < 0.5 * 2 * area:
                        faces.append((area, math.degrees(math.atan2(nz, nx)) % 90))
                out.append((textured, faces))
        return out

    def test_bl3286_the_museum_ground_floor_has_no_untextured_part_and_nothing_off_the_axes(self):
        rooms = last_import()
        room = rooms.get("PewterCity_Museum_1F")
        if room is None:
            self.skipTest("the import has no Pewter Museum ground floor")
        base = os.environ.get("ROOMS_ASSETS") or os.path.join(PROTO, "assets")
        for kind, item in room["pieces"].items():
            path = os.path.join(base, item["path"]) if item.get("path") else None
            if not path or not os.path.exists(path):
                continue
            parts = self.glb_parts(path)
            self.assertTrue(all(t for t, _ in parts), ("an untextured part", kind, item["source"]))
            if kind in self.MUSEUM_STRAIGHT:
                faces = [f for _, fs in parts for f in fs]
                total = sum(a for a, _ in faces)
                aligned = sum(a for a, ang in faces if min(ang, 90 - ang) <= 3.0)
                self.assertGreaterEqual(aligned / max(total, 1e-9), 0.8, ("a part turned off the room's axes", kind, item["source"]))


class Rules(unittest.TestCase):
    def setUp(self):
        try:
            import import_letsgo_rooms as R  # needs the importer's own packages (lz4, Pillow)
        except ImportError as e:
            self.skipTest(f"importer packages missing: {e}")
        self.R = R

    def test_an_escalator_is_both_its_cells_a_stairs_only_its_blocked_ones(self):
        # The Pokemon Center's escalator up (metatiles 2d8 and 2d9, the second the warp a player steps on, a walkable cell) and its
        # two cells are one piece's; a stairs' open cell is still the landing.
        table = json.load(open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8"))
        up = [r for r in table["rows"] if r["kind"] == "escalator up" and r["tileset"] == "secondary/pokemon_center"][0]
        self.assertEqual(up["ids"], ["2d8", "2d9"])
        a, b = int(up["ids"][0], 16), int(up["ids"][1], 16)
        cells = [a | (1 << 10), b, 0, 0]  # a blocked 2d8, the walkable warp 2d9; two plain cells
        world_map = {"source": "T", "tiles": [[0, 0], [0, 0]], "cells": cells, "behaviors": [0, 0x6A, 0, 0],
                     "tilesets": ["primary/general", "secondary/pokemon_center"]}
        self.assertEqual(self.R.room_kinds(world_map, table, []), ({"escalator up": (2, 1, False)}, []))
        # The same two cells as a stairs' metatiles (primary/building 016 blocked, 017 open): the blocked one only.
        stairs = {"source": "T", "tiles": [[0, 0], [0, 0]], "cells": [0x016 | (1 << 10), 0x017, 0, 0], "behaviors": [0, 0x6C, 0, 0],
                  "tilesets": ["primary/building", "secondary/pokemon_center"]}
        self.assertEqual(self.R.room_kinds(stairs, table, []), ({"stairs up": (1, 1, False)}, []))

    def test_a_cabin_door_on_a_plain_cell_of_the_plan_is_a_kind_of_the_room(self):
        # furn-made-by-rule: the S.S. Anne 3F corridor's cabin door at (0, 4) stands on a walkable cell with no behaviour: it was skipped, so no door was made.
        table = json.load(open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8"))
        row = [r for r in table["rows"] if r["kind"] == "cabin door" and r["tileset"] == "secondary/ss_anne"][0]
        mid = int(row["ids"][0], 16)
        world_map = {"source": "T", "tiles": [[0]], "cells": [mid], "behaviors": [0], "tilesets": ["primary/general", "secondary/ss_anne"]}
        self.assertEqual(self.R.room_kinds(world_map, table, []), ({"cabin door": (1, 1, False)}, []))

    def test_only_a_way_up_is_made_as_a_flight_where_the_rule_finds_none(self):
        import tempfile
        R = self.R
        out = os.path.join(tempfile.mkdtemp(), "f.glb")
        size, ys = R.stairs_up_piece(out, 2.0, 3.0)      # the flight borrowed-furn-b makes: the rule here only chooses it
        self.assertGreater(size[0], 1.5)
        self.assertGreater(size[2], 2.5)
        self.assertTrue(R.flight_instead_of_floor("stairs up") and R.flight_instead_of_floor("stairs"))
        self.assertFalse(R.flight_instead_of_floor("stairs down") or R.flight_instead_of_floor("escalator up"))

    def test_tokens(self):
        self.assertEqual(self.R.tokens("bm_tv011"), {"bm", "tv"})
        self.assertIn("spaceshuttle", self.R.tokens("object02_SpaceShuttle"))

    def test_a_raised_part_stands_on_the_base_of_its_own_object_not_on_a_plant_by_height(self):
        """The Safari Zone Office's glass table: Let's Go names a table's parts '<object><NN>_<part>_<N>', so 'table01_base_1' is the foot of
        'table01_glass_1' ('base' is a room surface word for other parts) and the plant16 standing in the same cells is not its support, though it
        is taller. An object with no such part still gets the tallest of the others (a PC on its desk)."""
        R = self.R
        self.assertEqual(R.object_of("table01_glass_1"), "table01")
        self.assertEqual(R.object_of("table01_base_1"), "table01")
        self.assertEqual(R.object_of("t002pc01_table01_glass_1"), "table01", "the names the Office really has carry the pack word first")
        self.assertEqual(R.object_of("t002pc01_table01_base_1"), "table01")
        self.assertIsNone(R.object_of("plant16"), "a name without an object word of its own")
        self.assertIsNone(R.object_of("bm_tv011"))
        self.assertIsNone(R.object_of("objset05_a_01"), "a set of separate objects (the marts' shelves) is no one object")
        self.assertIsNone(R.object_of("objset05_b_01"))

        class Fake:
            def __init__(self, parts):
                self.parts = parts  # (name, extent)
                self.m = {"bones": [{"name": "root", "parent": -1}] + [{"name": n, "parent": 0} for n, _ in parts]}

            def name(self, i):
                return self.m["bones"][i]["name"]

            def under(self, i):
                return [i]

            def extent(self, bones):
                return self.parts[bones[0] - 1][1]
        glass = ((0.0, 200.0), (70.0, 74.0), (0.0, 120.0))
        base = ((10.0, 190.0), (0.0, 70.0), (10.0, 110.0))
        plant = ((80.0, 120.0), (0.0, 75.0), (40.0, 80.0))
        both = Fake([("table01_glass_1", glass), ("table01_base_1", base), ("plant16", plant)])
        real = Fake([("t002pc01_table01_glass_1", glass), ("t002pc01_table01_base_1", base), ("plant16", plant)])
        self.assertEqual(R.support(real, 1, glass), 2, "the Office's real names: the table's base, not the taller plant")
        lumpy = Fake([("t002pc01_table01_glass_1", glass), ("t002pc01_table01_base_1", base), ("plant16", plant)])
        lumpy.objects = {4: (1, [], "lumps0")}      # a lump group cut from the glass top: its name is 'part#lumps0', its object is the part's
        lumpy.name = lambda i: "t002pc01_table01_glass_1#lumps0" if i == 4 else lumpy.m["bones"][i]["name"]
        self.assertEqual(R.support(lumpy, 4, glass), 2, "a lump group of the glass top stands on the table's base too, not on the taller plant")
        self.assertEqual(R.support(both, 1, glass), 2, "the table's base, not the taller plant")
        no_base = Fake([("table01_glass_1", glass), ("plant16", plant)])
        self.assertEqual(R.support(no_base, 1, glass), 2, "no part of its own object: the tallest of the others")
        desk = Fake([("bm_pc01", ((0.0, 50.0), (80.0, 100.0), (0.0, 50.0))), ("desk01", ((0.0, 90.0), (0.0, 80.0), (0.0, 90.0)))])
        self.assertEqual(R.support(desk, 1, desk.parts[0][1]), 2, "a PC on its desk is as before")

    def test_the_offices_real_glass_top_stands_on_its_own_table_base(self):
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "s001r01")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        m = self.R.Model(romfs, "s001r01/s001r0101_00")
        names = [b["name"] for b in m.m["bones"]]
        glass = [i for i, n in enumerate(names) if n.endswith("table01_glass_1")]
        base = [i for i, n in enumerate(names) if n.endswith("table01_base_1")]
        self.assertEqual((len(glass), len(base)), (1, 1), "the Office model has one table01_glass_1 and one table01_base_1 part")
        glass, base = glass[0], base[0]
        self.assertEqual(self.R.support(m, glass, m.extent([glass])), base, "the Office's own glass top: the table's base, not a plant")

    def test_building_of(self):
        b = self.R.building_of
        self.assertEqual([b("t002pc01"), b("t002fs01"), b("t003gym"), b("r002g01"), b("t001r01")],
                         ["center", "mart", "gym", "gate", "house"])

    def columns(self, points):
        """A model's vertex columns as Model.mesh gives them (import_letsgo_rooms.Columns), of a mesh of these positions alone."""
        mesh = dict(attrs=[dict(type=0, fmt=0, count=3)], data=b"".join(struct.pack("<3f", *p) for p in points))
        return self.R.Columns(mesh)

    def test_a_quarter_turn_makes_east_face_south(self):
        cols = self.columns([(1.0, 0.0, 0.0), (0.0, 5.0, 0.0)])
        tris = [(0, (0, 1, 1), cols, [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0)])]
        out = self.R.turned(tris, 1, (0.0, 0.0))
        p = out[0][2][0][0]
        self.assertTrue(math.isclose(p[0], 0.0, abs_tol=1e-9) and math.isclose(p[2], 1.0), p)
        self.assertEqual(out[0][3][0], (0.0, 0.0, 1.0))

    def test_a_base_is_never_drawn_twice(self):
        manifest = {"rooms": {"r": {"pieces": {"a": {"source": "x/y:p+base"}, "b": {"source": "x/y:q+base"}}}}}
        self.assertEqual(len(self.R.doubled_bases(manifest)), 1)
        manifest["rooms"]["r"]["pieces"]["b"] = {"joined_into": "a", "source": "x/y:base"}
        self.assertEqual(self.R.doubled_bases(manifest), [])

    def test_fit_takes_the_better_turn_and_a_piece_covers_half_its_cells(self):
        bed = ([0, 132], [0, 74], [0, 221])  # 1.32 x 2.21 cells
        self.assertAlmostEqual(self.R.fit(bed, 1, (1, 3)), 1 / 1.32, places=3)
        frame = ([0, 296], [0, 26], [0, 20])
        self.assertFalse(self.R.covers_half(frame, 1.0, (3, 1)))
        self.assertTrue(self.R.covers_half(([0, 104], [0, 65], [0, 65]), 0.96, (1, 1)))

    def test_neighbours_join_two_touching_pieces(self):
        groups = {"PC": [{(1, 1)}], "desk": [{(2, 1)}], "TV": [{(6, 4)}]}
        self.assertEqual(self.R.neighbours(groups, "PC", "desk"), (2, 1))
        self.assertIsNone(self.R.neighbours(groups, "PC", "TV"))

    def test_a_cluster_is_split_into_its_objects_and_never_a_candidate_whole(self):
        # Three separate boxes of one kind in one part (each two triangles), one tiny bit beside the first.
        def quad(x, z, w):
            cols = {0: [(x, 0.0, z), (x + w, 0.0, z), (x + w, 50.0, z + w), (x, 50.0, z + w)]}
            nr = [(0.0, 1.0, 0.0)] * 4
            return [(0, (0, 1, 2), cols, nr), (0, (0, 2, 3), cols, nr)]
        tris = quad(0, 0, 100) + quad(300, 0, 100) + quad(600, 0, 100) + quad(101, 0, 1)
        m = object.__new__(self.R.Model)
        m.m = {"bones": [{"name": "rock", "parent": -1}]}
        m.objects, m.splits, m.folder, m.extents = {}, {}, "t003gym", {}
        m.triangles = lambda bones, drop=(), _t=tris, _m=m: [t for b in bones for t in (_m.objects[b][1] if b in _m.objects else _t)]
        m.extent = lambda bones, _m=m: self.R.Model.extent(_m, bones)
        ids = m.split(0)
        self.assertEqual(len(ids), 3, "three objects (the tiny bit joins the nearest)")
        widths = sorted(round(m.extent([i])[0][1] - m.extent([i])[0][0]) for i in ids)
        self.assertEqual(widths, [100, 100, 102])
        self.assertTrue(all(round(m.extent([i])[0][1] - m.extent([i])[0][0]) < 700 for i in ids), "none is the whole cluster")
        self.assertEqual(m.split(0), ids, "split once")

    def test_a_correction_row_names_a_part_a_lump_group_or_an_object_of_a_cluster_by_the_names_the_search_gives(self):
        # 0.17.1: the Hideout's fourth-floor vent is `vent01_03#0` of the third floor's model: an object of a cluster part. A row
        # naming it stopped the whole import (a part looked up by its bone name only); one rule resolves every name the search makes.
        m = object.__new__(self.R.Model)
        m.key = "t007r08/t007r0803_00"
        m.m = {"bones": [{"name": "root", "parent": -1}, {"name": "vent01_03", "parent": 0}]}
        m.objects, m.splits = {7: (1, [], 0), 8: (1, [], 1)}, {1: [7, 8]}
        m.split = lambda bone: m.splits.get(bone, [])
        m.lump_groups = lambda bone, cells, contain=True, figures=True: []
        self.assertEqual(self.R.hand_part(m, "vent01_03", (1, 1)), 1, "a part by its own name")
        self.assertEqual(self.R.hand_part(m, "vent01_03#1", (1, 1)), 8, "an object of a cluster part")
        with self.assertRaises(SystemExit):
            self.R.hand_part(m, "vent01_03#5", (1, 1))

    def test_a_window_of_lumps_a_row_names_takes_what_touches_it_never_half_a_flight(self):
        # S.S. Anne 1F corridor: the staircase part holds two flights of many step lumps; a 2x3-cell window took the upper half of the up flight only.
        # Lumps 0-1-2 are steps of one flight (each touches the next through lump_stack); lump 3 is another flight far away.
        R = self.R
        m = object.__new__(R.Model)
        m.m = {"bones": [{"name": "stairs01", "parent": -1}]}
        t = [("t0",), ("t1",), ("t2",), ("t3",)]
        m.lump_cache = {0: [([0, 1, 0, 1], [t[0]]), ([1, 2, 0, 1], [t[1]]), ([2, 3, 0, 1], [t[2]]), ([9, 10, 0, 1], [t[3]])]}
        m.near_cache = {("stack", 0): [[1], [0, 2], [1], []]}
        m.objects, m.grouped, m.splits = {5: (0, [t[0]], "lumps0"), 6: (0, [t[3]], "lumps1")}, {5: "closed"}, {}
        whole = m.whole_of_group(5)
        self.assertNotEqual(whole, 5, "a new object: the shared group stays as it is")
        self.assertEqual(m.objects[whole], (0, [t[0], t[1], t[2]], "lumps0"))
        self.assertEqual(m.objects[5], (0, [t[0]], "lumps0"))
        self.assertEqual(m.grouped[whole], "closed")
        self.assertEqual(m.name(whole), "stairs01#lumps0", "the name a row gave")
        self.assertEqual(m.whole_of_group(6), 6, "a group that touches nothing outside it comes back as it is")
        # the one rule for every row: hand_part gives the whole of a lump group, not the group
        m.lump_groups = lambda bone, cells, contain=True, figures=True: [5, 6]
        self.assertEqual(R.hand_part(m, "stairs01#lumps0", (2, 3)), whole)
        self.assertEqual(R.hand_part(m, "stairs01#lumps1", (2, 3)), 6)

    def test_the_corridors_own_staircase_is_its_whole_up_flight(self):
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "t006r0302")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        m = self.R.Model(romfs, "t006r0302/t006r0302_00")
        i = self.R.hand_part(m, "stairs01_t006r0302#lumps0", (2, 3))
        (x0, x1), (y0, y1), _ = m.extent([i])
        self.assertEqual((round(x0), round(x1), round(y0), round(y1)), (-210, 221, 0, 281), "the whole up flight (4.3 cells long, 2.81 high), not x -210..9")

    def test_a_rock_cell_takes_a_lump_or_a_small_group_of_the_gyms_own_rocks(self):
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "t003gym")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        m = self.R.Model(romfs, "t003gym/t003gym01_00")
        rock = next(i for i, b in enumerate(m.m["bones"]) if b["name"] == "rock")
        whole = m.extent([rock])
        ids = m.lump_groups(rock, (1, 1))
        self.assertTrue(ids, "the Gym's own rocks give a piece for a rock cell")
        for i in ids:
            e = m.extent([i])
            w, d = e[0][1] - e[0][0], e[2][1] - e[2][0]
            self.assertTrue(w <= 125 and d <= 125 and w * d >= 5000, (m.name(i), w, d))
            self.assertLess(w, whole[0][1] - whole[0][0], "never the whole cluster")
        self.assertGreater(m.extent([ids[0]])[1][1], 50, "the fullest is a rock, not flat rubble")

    def test_height_is_never_scaled_and_each_floor_axis_is_squeezed_alone(self):
        counter = ([0, 685], [0, 69], [0, 420])
        sx, sz, fits = self.R.squeeze(counter, 0, (7, 3))
        self.assertEqual((sx, round(sz, 3), fits), (1.0, round(3 / 4.2, 3), True))
        tv = ([0, 205], [0, 119], [0, 96])  # a TV on its stand, facing south
        sx, sz, fits = self.R.squeeze(tv, 0, (0.92, 0.92))
        self.assertLess(sx, 0.5)
        self.assertFalse(fits, "squeezed past a half: not a fit, never turned to fit")
        self.assertEqual(self.R.squeeze(tv, 1, (0.92, 0.92))[:2], (min(1.0, 0.92 / 0.96), min(1.0, 0.92 / 2.05)))

    def test_every_piece_is_made_for_the_side_the_plan_lays_it(self):
        # RC-11n: over the last room import (if there is one here), the squeeze each piece was counted with is the
        # squeeze its made size needs on the plan's size in the plan's frame; a width and depth swapped turns it red.
        rooms = last_import()
        bad, checked = squeeze_mismatches(rooms)
        self.assertEqual(bad, [])
        self.assertGreater(checked, 50)  # 90 pieces and stairs over the 20 rooms

    def test_a_swapped_squeeze_is_caught(self):
        # The proof that the test above can fail: one piece whose counted squeeze has width and depth swapped.
        rooms = {"r": {"pieces": {"escalator up": {"size": [2.84, 1.78, 1.94], "want": [1.0, 1.0], "counted": [1.0 / 1.94, 1.0 / 2.84]}}}}
        bad, checked = squeeze_mismatches(rooms)
        self.assertEqual((len(bad), checked), (1, 1))
        rooms["r"]["pieces"]["escalator up"]["counted"] = [1.0 / 2.84, 1.0 / 1.94]
        self.assertEqual(squeeze_mismatches(rooms), ([], 1))
        # A piece hung on a wall (the made cabin door, as the import writes it): no depth on the plan, so its width alone is compared,
        # and a width counted wrong is still caught.
        door = {"size": [0.92, 2.02, 0.156], "want": [1.0, 0.0], "counted": [1.0, 1.0]}
        self.assertEqual(squeeze_mismatches({"r": {"pieces": {"cabin door": door}}}), ([], 1))
        door["want"] = [0.46, 0.0]
        self.assertEqual(len(squeeze_mismatches({"r": {"pieces": {"cabin door": door}}})[0]), 1)

    def test_mirrored_keeps_faces_out(self):
        cols = self.columns([(1.0, 0.0, 0.0), (2.0, 0.0, 0.0), (1.0, 0.0, 1.0)])
        out = self.R.mirrored([(0, (0, 1, 2), cols, [(1.0, 0.0, 0.0)] * 3)], 0.0)
        self.assertEqual(out[0][1], (0, 2, 1))
        self.assertEqual(out[0][2][0][1][0], -2.0)
        self.assertEqual(out[0][3][0], (-1.0, 0.0, 0.0))

    def test_size_cost_prefers_the_nearer_size_and_a_tall_piece_for_a_tall_one(self):
        small = ([0, 100], [0, 60], [0, 50])
        tall = ([0, 100], [0, 180], [0, 50])
        self.assertLess(self.R.size_cost(tall, 0, (1, 0.5, True)), self.R.size_cost(small, 0, (1, 0.5, True)))
        self.assertEqual(self.R.size_cost(small, 0, (1, 0.5, False)), self.R.size_cost(small, 0, (1, 0.5)))

    def test_a_part_is_measured_once_however_often_the_search_asks(self):
        # BL-3211: the search asks about the same parts for every kind of every room; a model works a part out once.
        import tempfile
        R = self.R
        with tempfile.TemporaryDirectory() as romfs:
            os.makedirs(os.path.join(romfs, "bin", "field", "model", "a_house"))
            open(os.path.join(romfs, "bin", "field", "model", "a_house", "a_house01.gfbmdl"), "wb").close()
            real = R.gfbmdl.load
            R.gfbmdl.load = lambda data: {"bones": [{"name": "root", "parent": -1}, {"name": "bm_tv01", "parent": 0}], "groups": [], "meshes": [], "materials": []}
            try:
                mdl = R.Model(romfs, "a_house/a_house01")
            finally:
                R.gfbmdl.load = real
        cols = {0: [(0.0, 0.0, 0.0), (40.0, 30.0, 0.0), (0.0, 0.0, 20.0)]}
        asked = []

        def triangles(bones, drop=()):
            asked.append(tuple(bones))
            return [(0, (0, 1, 2), cols, [(0.0, 1.0, 0.0)] * 3)]
        mdl.triangles = triangles
        first, found = mdl.extent([1]), mdl.candidates(["tv"], False)
        worked = len(asked)
        for _ in range(3):
            self.assertEqual(mdl.extent([1]), first)
            self.assertEqual(mdl.candidates(["tv"], False), found)
        self.assertEqual(len(asked), worked, "asked again: the part's triangles were gone through again")
        # the caller owns the list it gets: one that adds to it leaves the model's own alone
        mdl.candidates(["tv"], False).append("more")
        self.assertEqual(len(mdl.candidates(["tv"], False)), 1)
        # the selection reads a part's shape without its triangles, and the cut gets them
        self.assertIsNone(R.made(mdl, [1], False, False)[0])
        self.assertEqual(len(R.made(mdl, [1], False)[0]), 1)

    def test_rc16_what_stands_on_the_floor_touches_it(self):
        # RC-16, over the last import: no floor piece (not hung on a wall, not stairs, not a hole) floats or sinks. Run
        # on the 0.10.2 import it names the six floor cushions (0.375 up) and the Pewter rock (0.2).
        classes = load("room-kinds.json")["kinds"]
        bad = []
        for room, entry in last_import().items():
            for kind, item in entry["pieces"].items():
                if "y" not in item or classes.get(kind, {}).get("class") not in ("piece", "cushion", "cover"):
                    continue
                if str(item.get("source", "")).startswith("made:"):
                    continue  # RC-28: a beam made by rule hangs between its posts on purpose
                if abs(item["y"][0]) > 0.03:
                    bad.append((room, kind, item["y"][0]))
        self.assertEqual(bad, [])

    def test_rc12_the_parts_on_one_support_are_one_piece(self):
        # A PC's tower, monitor and keyboard stand on one desk and are unlike: one piece. Copies of one object (four TVs)
        # and objects with no support stay rivals.
        import tempfile
        R = self.R
        with tempfile.TemporaryDirectory() as romfs:
            os.makedirs(os.path.join(romfs, "bin", "field", "model", "a_house"))
            open(os.path.join(romfs, "bin", "field", "model", "a_house", "a_house01.gfbmdl"), "wb").close()
            real = R.gfbmdl.load
            R.gfbmdl.load = lambda data: {"bones": [{"name": "root", "parent": -1}, {"name": "bm_desk01", "parent": 0}, {"name": "bm_pc01", "parent": 0}], "groups": [], "meshes": [], "materials": []}
            try:
                mdl = R.Model(romfs, "a_house/a_house01")
            finally:
                R.gfbmdl.load = real

        def tris(x0, x1, y0, y1, n):
            pts = [(x0, y0, 0.0), (x1, y0, 0.0), (x0, y1, 40.0)]
            return [(0, (0, 1, 2), {0: pts}, [(0.0, 1.0, 0.0)] * 3) for _ in range(n)]
        desk = tris(0.0, 200.0, 0.0, 65.0, 1)
        parts = {3: tris(10.0, 40.0, 65.0, 120.0, 1), 4: tris(50.0, 130.0, 65.0, 135.0, 3), 5: tris(60.0, 100.0, 65.0, 70.0, 2)}
        real_triangles = mdl.triangles
        mdl.triangles = lambda bones, drop=(): desk if list(bones) == [1] else sum((real_triangles([b]) for b in bones), [])
        for i, t in parts.items():
            mdl.objects[i] = (2, t, i - 3)
        together = mdl.together([3, 4, 5])
        self.assertEqual(len(together), 1)
        self.assertEqual(len(mdl.objects[together[0]][1]), 6)
        # copies of one object are rivals
        for i in (6, 7):
            mdl.objects[i] = (2, tris(10.0 + 60 * (i - 6), 40.0 + 60 * (i - 6), 65.0, 120.0, 2), i - 6)
        self.assertEqual(mdl.together([6, 7]), [6, 7])

    def test_rc13a_a_joined_kind_joins_only_where_every_piece_has_its_partner(self):
        groups = {"plant": [{(1, 1)}, {(5, 5)}], "counter": [{(1, 2), (2, 2)}]}
        self.assertFalse(self.R.partnered(groups, "plant", "counter"), "the plant at (5, 5) has no counter")
        groups["plant"] = [{(1, 1)}]
        self.assertTrue(self.R.partnered(groups, "plant", "counter"))
        groups["counter"].append({(8, 8)})
        self.assertFalse(self.R.partnered(groups, "plant", "counter"), "the counter at (8, 8) would be drawn nowhere")

    def test_rc19_no_piece_is_drawn_squeezed_below_half(self):
        # RC-19: a piece is never squeezed below half of its size on an axis; where nothing fits it is scaled as a whole and
        # marked unbound, and the game leaves it out (its cells show blocks) while it builds the rest of the room (maps batch 2,
        # b6df47c95: one piece never drops a room to blocks). Over the last import: no piece's worst squeeze is below the bound
        # unless it is unbound (left out) or its room has a status in rooms.json (not built) or was released (RC-24).
        rooms = last_import()
        # RC-24: a room released as built keeps its pieces whatever the bound says; its squeeze is listed as a fault.
        listed = load("rooms.json")["rooms"]
        status = {r["map"]: r.get("status") or r.get("released") for r in listed}
        self.assertEqual(rc19_below_bound(rooms, status), [])

    def test_rc22_a_part_that_floats_over_the_rest_of_its_piece_and_a_loose_chip_are_left_off(self):
        R = self.R

        def box(x0, x1, y0, y1, z0, z1, base):
            pts = [(x0, y0, z0), (x1, y0, z0), (x0, y1, z1), (x1, y1, z1)]
            cols = {0: pts}
            return [(0, (0, 1, 2), cols, [(0.0, 1.0, 0.0)] * 4), (0, (1, 2, 3), cols, [(0.0, 1.0, 0.0)] * 4)]
        body = box(0, 200, 0, 78, 0, 70, 0)            # a desk
        books = box(60, 100, 135, 157, 20, 60, 0)      # books hanging 57 over it (they stand on a PC that is another piece)
        on_it = box(60, 100, 78, 114, 20, 60, 0)       # a lamp standing on the desk
        chip = box(210, 225, 0, 10, 10, 25, 0)         # a little thing lying on the floor
        kept = R.tidy(body + books + on_it + chip)
        self.assertEqual(len(kept), len(body + on_it))

    def test_bl3290_a_book_pile_in_the_air_is_left_off_though_its_books_hold_each_other(self):
        R = self.R

        def box(x0, x1, y0, y1, z0, z1):
            pts = [(x0, y0, z0), (x1, y0, z0), (x0, y1, z1), (x1, y1, z1)]
            cols = {0: pts}
            return [(0, (0, 1, 2), cols, [(0.0, 1.0, 0.0)] * 4), (0, (1, 2, 3), cols, [(0.0, 1.0, 0.0)] * 4)]
        # Oak's lab desk as Let's Go has it: thin parts (a top, side panels), and two books 57 over the top, each of them
        # a larger box than any one part of the desk.
        desk = box(-97, 97, 77, 78, -36, 36) + box(-95, -94, 0, 68, -33, 34) + box(90, 91, 0, 68, -33, 34)
        books = box(46, 88, 135, 146, -12, 31) + box(46, 88, 146, 157, -12, 31)
        self.assertEqual(len(R.tidy(desk + books)), len(desk))
        # What stands on the top stays.
        lamp = box(46, 88, 79, 120, -12, 31)
        self.assertEqual(len(R.tidy(desk + lamp)), len(desk + lamp))

    def test_rc20_a_table_is_plain_outside_a_house(self):
        t = load("room-kinds.json")["kinds"]
        self.assertEqual(t["table"]["plain"], ["house"])

    def test_rc20_no_kind_borrows_another_kinds_words(self):
        # A shelf is not a glass case and a glass case is not a shelf: the Marts' shelves were long glass cases.
        t = load("room-kinds.json")["kinds"]
        self.assertNotIn("showcase", t["shelf"]["letsgo"])
        self.assertNotIn("shelf", t["display case"]["letsgo"])

    def test_rc19_a_repeated_kind_is_whole_pieces_none_squeezed_below_half(self):
        # RC-19 (i), numbers worked by hand, as changed by ROOM-PIECES K5 (decided 12-21): the reason of this test stands (no piece is squeezed under half), and
        # the new rule keeps more of it: along the run no piece is squeezed at all. N = floor(run / piece) whole pieces at true size, centred; what is left of the
        # run is the plan's bare cells (the kind's bar or the wall picture's block). Only where not one whole piece fits along the run the old rule stays.
        # A bookcase 1.5 wide, 0.65 deep (a 150 x 65 footprint), on 2.92 x 0.92 cells: 2.92 / 1.5 = 1.95 -> ONE piece at 1.0 (the old rule laid two
        # squeezed to 0.973), 0.92 / 0.65 = 1.4 -> 1 row, which fits (1.0).
        R = self.R
        sx, sz, fits, nw, nd = R.repeat_squeeze(([0, 150], [0, 100], [0, 65]), 0, (2.92, 0.92))
        self.assertEqual((sx, sz, fits, nw, nd), (1.0, 1.0, True, 1, 1))
        # The same piece as Let's Go made it turned a quarter (65 along x, 150 along z): the quarter turn swaps its sides first.
        sx, sz, fits, nw, nd = R.repeat_squeeze(([0, 65], [0, 100], [0, 150]), 1, (2.92, 0.92))
        self.assertEqual((sx, sz, fits, nw, nd), (1.0, 1.0, True, 1, 1))
        # A run of 6.92 x 0.92 on a 1.82 x 0.92 piece (K5's test 7): three pieces, none squeezed; the 1.46 left is bare cells.
        sx, sz, fits, nw, nd = R.repeat_squeeze(([0, 182], [0, 100], [0, 92]), 0, (6.92, 0.92))
        self.assertEqual((sx, sz, fits, nw, nd), (1.0, 1.0, True, 3, 1))
        # Across the run RC-11j's squeeze stays: 1.16 deep on 0.92 is 0.793.
        sx, sz, fits, nw, nd = R.repeat_squeeze(([0, 182], [0, 100], [0, 116]), 0, (6.92, 0.92))
        self.assertEqual((sx, round(sz, 3), fits, nw, nd), (1.0, 0.793, True, 3, 1))
        # A 3.8 wide case on one 0.92 cell: not one whole piece fits, so the old rule: one piece squeezed to 0.92 / 3.8 = 0.242: not a fit (it is passed over).
        sx, sz, fits, nw, nd = R.repeat_squeeze(([0, 380], [0, 100], [0, 90]), 0, (0.92, 0.92))
        self.assertEqual((round(sx, 3), fits, nw, nd), (0.242, False, 1, 1))

    def test_d956_a_flight_is_a_way_down_when_it_descends_more_than_it_rises(self):
        import import_letsgo_rooms as R
        ext = lambda lo, hi: ((0, 100), (lo, hi), (0, 100))
        # The two flights of the four entrances, with the extents Let's Go's models give them (measured with the importer's Model; the models
        # themselves are not in CI, so the test types the measured extents):
        # r005u0101's own stairs_r005u0101 spans y -590.0 to 55.2 (it sinks below the floor, its rim stands 55.2 above it): a way DOWN, which
        # the old rule (a way down only when the highest point is 5.0 or less) called a way up and passed over for a hand row;
        self.assertEqual(R.flight_way(ext(-590.0, 55.2)), "down")
        # and the ship's B1F flight stairs01_t006r0305 (the piece the hand rows forced) spans 0.0 to 280.9: a way UP.
        self.assertEqual(R.flight_way(ext(0.0, 280.9)), "up")
        # the mirror of each (a flight that rises 590 and sinks 55.2, one that sinks 280.9 and rises nothing).
        self.assertEqual(R.flight_way(ext(-55.2, 590.0)), "up")
        self.assertEqual(R.flight_way(ext(-280.9, 0.0)), "down")
        # a flight that descends and rises the same is neither (named by the caller, never guessed).
        self.assertIsNone(R.flight_way(ext(-100, 100)))
        self.assertIsNone(R.flight_way(ext(0, 0)))
        # stairs_entry turns the side one steps on from to face south by the same rule: a flight as made (triangles by their corners), rising
        # toward +z (low edge at -z) is stepped on from -z (a half turn), one sinking toward -z (a way down, high edge at +z) from +z; a flight with
        # no way stops by name.
        tri = lambda pts: (0, [0, 1, 2], (pts,))
        rise = [tri([(0, 0, 0), (100, 0, 0), (0, 300, 100)]), tri([(100, 0, 0), (100, 300, 100), (0, 300, 100)])]
        self.assertEqual(R.stairs_entry(None, rise, ((0, 100), (0, 300), (0, 100)), "up"), 2)
        sink = [tri([(0, -590, 0), (100, -590, 0), (0, 55, 100)]), tri([(100, -590, 0), (100, 55, 100), (0, 55, 100)])]
        self.assertEqual(R.stairs_entry(None, sink, ((0, 100), (-590, 55), (0, 100)), "down"), 0)
        with self.assertRaises(ValueError):
            R.stairs_entry(None, rise, ((0, 100), (-100, 100), (0, 100)), None)
        # The way is the whole part's, never the made piece's own reading: PewterCity_Museum_1F's stairs_03 spans -213.4 to 294.0 whole (a way up) but -213.4 to 70.0 as
        # made (wall panel left out), which read alone is a way down. Given its whole part's way "up" the turn is the way up's, whatever the made extent says.
        self.assertEqual(R.flight_way(ext(-213.4, 294.0)), "up")
        self.assertEqual(R.flight_way(ext(-213.4, 70.0)), "down")
        # Given the whole part's way "up" the turn is the way up's whatever the made extent reads (`rise` as made reads down here): one source for the way.
        self.assertEqual(R.stairs_entry(None, rise, ((0, 100), (-213.4, 70.0), (0, 100)), "up"), 2)
        # A flight AS PLACED goes the way of the side the turn makes the one stepped on from (hand rows are checked by this): `rise` is stepped on from its low -z edge (2)
        # for a way up, from its high +z edge (0) for a way down; `sink` the other way round. Whatever the part's own heights, the placed turn decides.
        e_rise, e_sink = ((0, 100), (0, 300), (0, 100)), ((0, 100), (-590, 55), (0, 100))
        self.assertEqual(R.placed_way(rise, e_rise, 2), "up")
        self.assertEqual(R.placed_way(rise, e_rise, 0), "down")
        self.assertEqual(R.placed_way(sink, e_sink, 0), "down")
        self.assertEqual(R.placed_way(sink, e_sink, 2), "up")

    def test_look_route11_gate_2f_its_own_stairs_is_the_way_down_and_no_hand_row_forces_the_ships_flight(self):
        """look-route11-gate-2f-stray-panel-and-bin: Route11_EastEntrance_2F's way down was a hand row (RC-28) forcing the ship's B1F flight
        stairs01_t006r0305, which RISES 280.9 (a tall brown panel at the room's edge), because the old rule called the room's own stairs bm_stairs03 a way up
        (its highest point is 50.0, over the old fixed 5.0). bm_stairs03 spans y -240.0 to 50.0 (measured with the importer's Model on r011g01/r011g0102_00;
        the models are not in this test): by D-956 `flight_way` it is a way down, so the pick takes it and the hand row is gone."""
        import import_letsgo_rooms as R
        self.assertEqual(R.flight_way(((8398.5, 8825.0), (-240.0, 50.0), (796.8, 997.7))), "down")
        self.assertEqual(R.flight_way(((0.0, 1.0), (0.0, 280.9), (0.0, 1.0))), "up")   # the flight the row forced
        rows = [h for h in load("rooms.json")["corrections"] if h.get("map") == "Route11_EastEntrance_2F"]
        self.assertEqual([h["piece"] for h in rows if "stairs" in h.get("piece", "")], [], "no hand row forces a stairs piece in Route11_EastEntrance_2F")

    def test_every_hand_row_of_a_piece_names_a_kind_its_rooms_plan_lays(self):
        """A hand row (rooms.json corrections with a "piece") applies to the kind of its cell as the import reads it (`fr_kind_at`, the table's kind or a
        row's) when its room's plan lays that kind: a row on a cell of a kind the plan does not lay is never read. The S.S. Anne 1F corridor's row at
        (1, 7) named its stairs by the table's kind "stairs", which the plan names "stairs up" since D-965: it never applied and is gone (the stairs
        rule, #1104, draws the very flight it named, cut to its cells). Census over every row: 68 rows (86 before D-1285 took out the Centers' healing-machine copies) (#1109 added the Celadon Department Store
        1F's telephone, BUG-e80b5066 the Safari Zone entrance's counter), each applies."""
        import game_data
        world = {m["source"]: m for m in json.load(open(game_data.data_file("world.json", PROTO), encoding="utf-8"))["maps"]}
        table = load("room-kinds.json")
        corrections = load("rooms.json")["corrections"]
        plans = load("room-plans.json")["rooms"]
        rows = [c for c in corrections if c.get("piece")]
        dead = [(c["map"], c["at"], self.R.fr_kind_at(world[c["map"]], table, c["at"], corrections, c["map"])) for c in rows
                if self.R.fr_kind_at(world[c["map"]], table, c["at"], corrections, c["map"]) not in {p["kind"] for p in plans.get(c["map"], [])}]
        self.assertEqual(dead, [], "hand rows whose cell's kind the room's plan does not lay: never read")
        # What the census guarded was never the number: each hand row names a room that is built (a room of rooms.json with no status) and a cell of
        # its map, once (two rows on one cell fight), and its kind is laid by the plan (the check above). A new row needs no count changed.
        built = {r["map"] for r in load("rooms.json")["rooms"] if not r.get("status")}
        self.assertEqual([c["map"] for c in rows if c["map"] not in built], [], "a hand row of a room that is not built is never read")
        seen = [(c["map"], tuple(c["at"])) for c in rows]
        self.assertEqual(sorted(k for k in set(seen) if seen.count(k) > 1), [], "two piece rows on one cell")
        self.assertEqual([c["at"] for c in rows if not (0 <= c["at"][0] < len(world[c["map"]]["tiles"][0]) and 0 <= c["at"][1] < len(world[c["map"]]["tiles"]))], [], "a row off its map")
        self.assertNotIn(("SSAnne_1F_Corridor", [1, 7]), [(c["map"], c["at"]) for c in rows])

    def test_the_ss_anne_kitchens_counter_fits_each_of_its_counters_at_half_or_more(self):
        """RC-19: the S.S. Anne kitchen's hand row gives every counter of the room one piece, laid once per cell; the galley's own unit (2.55 m) was
        drawn at 0.36 across its two counters one cell wide. The row's piece, as the row takes it (`hand_part`: what touches its lumps comes with it),
        is squeezed to half or more on every counter the plan lays (`repeat_squeeze`), and its top stands at the galley's counters' 0.70 m."""
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "t002r02")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        import piece_tops
        R = self.R
        name = "SSAnne_Kitchen"
        row = [c for c in load("rooms.json")["corrections"] if c["map"] == name and c.get("piece")]
        self.assertEqual(len(row), 1)
        key, part = row[0]["piece"].split(":")
        m = R.Model(romfs, key)
        R.ROOM[0] = name
        R.TIDY[0] = True
        bone = R.hand_part(m, part, row[0]["piece_cells"], True)
        tris, e, q, _ = R.made(m, [bone], False)
        sizes = [tuple(p["size"]) for p in load("room-plans.json")["rooms"][name] if p["kind"] == "counter" and not p.get("group")]
        self.assertEqual(len(sizes), 9)
        worst = min(min(R.repeat_squeeze(e, q, w)[:2]) for w in sizes)
        self.assertGreaterEqual(worst, 0.5, f"{row[0]['piece']} on the kitchen's counters: {worst:.3f}")
        centre = ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2)
        surface = [tuple((p[0] / R.UNIT, p[1] / R.UNIT, p[2] / R.UNIT) for p in (t[2][0][v] for v in t[1])) for t in R.turned(tris, q, centre)]
        self.assertAlmostEqual(piece_tops.rest(surface), 0.70, places=2)

    def test_the_safari_zone_entrances_counter_is_a_counter_standing_over_its_cells(self):
        """BUG-e80b5066: the Safari Zone's own model (s001r01) holds no counter. Its part named counter is one mesh of the zone's ground layers
        and low tilted wall panels, and the lump the rules took for the entrance's two counters (#lumps4) stood 0.26 m high at its top, in
        tilted shards. The hand row's piece, as the row takes it, is one counter: it stands on the floor, its top at a counter's 0.64 m, and
        it fits both counters (six cells long) at half or more."""
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "t008fs01")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        import piece_tops
        R = self.R
        name = "FuchsiaCity_SafariZone_Entrance"
        row = [c for c in load("rooms.json")["corrections"] if c["map"] == name and c.get("piece")]
        self.assertEqual([c["piece"] for c in row], ["t008fs01/t008fs01_00:counter_01"])
        key, part = row[0]["piece"].split(":")
        m = R.Model(romfs, key)
        R.ROOM[0] = name
        R.TIDY[0] = True
        bone = R.hand_part(m, part, row[0].get("piece_cells"), True)
        tris, e, q, _ = R.made(m, [bone], False)
        sizes = [tuple(p["size"]) for p in load("room-plans.json")["rooms"][name] if p["kind"] == "counter"]
        self.assertEqual([tuple(round(v, 2) for v in w) for w in sizes], [(5.92, 0.92)] * 2)
        worst = min(min(R.repeat_squeeze(e, q, w)[:2]) for w in sizes)
        self.assertGreaterEqual(worst, 0.5, f"{row[0]['piece']} on the entrance's counters: {worst:.3f}")
        self.assertLess(abs(e[1][0]) / R.UNIT, 0.05, "it stands on the floor")
        centre = ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2)
        surface = [tuple((p[0] / R.UNIT, p[1] / R.UNIT, p[2] / R.UNIT) for p in (t[2][0][v] for v in t[1])) for t in R.turned(tris, q, centre)]
        self.assertAlmostEqual(piece_tops.rest(surface), 0.64, places=2)

    def test_the_last_import_draws_the_safari_zone_entrances_counter_over_every_counter_cell(self):
        """BUG-e80b5066, over the last room import: the entrance's counter is the hand row's, and it stands over every counter cell, so the
        import covers none of them with a block (no counter `fill`; with the shards every counter cell had one)."""
        rooms = last_import()
        name = "FuchsiaCity_SafariZone_Entrance"
        if name not in rooms:
            self.skipTest(f"the last room import has no {name}")
        art = rooms[name]["pieces"]["counter"]
        self.assertEqual(art["source"], "t008fs01/t008fs01_00:counter_01")
        self.assertNotIn("unbound", art)
        self.assertGreaterEqual(art["worst"], 0.5)
        self.assertEqual([f["at"] for f in rooms[name].get("fill", []) if f["kind"] == "counter"], [])

    def test_rc19_a_staircase_keeps_its_height_and_is_squeezed_no_further_than_0_45(self):
        # A way up must reach the height it leads to: a staircase none of whose kind fits is fitted along its run at its full
        # height, squeezed to no less than 0.45 (the listed fault); below that its room is not built.
        import import_letsgo_rooms as R
        self.assertEqual(R.STAIRS_BOUND, 0.45)
        status = {r["map"]: r.get("status") or r.get("released") for r in load("rooms.json")["rooms"]}
        self.assertEqual(rc19_stairs_below_bound(last_import(), status, R.STAIRS_BOUND), [])

    def test_rc19_the_two_import_checks_run_on_a_made_room_list(self):
        # The two checks above need a real import (skipped on CI); the same functions on a made rooms.json list run everywhere.
        import import_letsgo_rooms as R
        rooms = {
            "Made_Kitchen": {"pieces": {"food": {"worst": 0.272}, "cupboard": {"worst": 0.6}}},
            "Made_Cellar": {"pieces": {"cupboard": {"worst": 0.321, "unbound": 0.321}, "stairs up": {"worst": 0.339, "unbound": 0.339}}},
            "Made_Stairs": {"pieces": {"stairs up": {"worst": 0.44}, "stairs down": {"worst": 0.45}}},
            "Made_Released": {"pieces": {"table": {"worst": 0.1}}},
        }
        status = {"Made_Released": "released"}
        self.assertEqual(rc19_below_bound(rooms, status), [("Made_Kitchen", "food", 0.272, None), ("Made_Stairs", "stairs up", 0.44, None)])
        self.assertEqual(rc19_stairs_below_bound(rooms, status, R.STAIRS_BOUND), [("Made_Stairs", "stairs up")])

    def test_rc19_a_kind_is_within_the_bound_on_every_piece_size_the_plan_lays_not_the_largest_only(self):
        # The four Safari rest houses' cupboard: 5.243 wide, 2.866 deep, laid as a 3.92 x 1.92 group box (the largest) and a 1.92 x 0.92 piece. On the
        # box it squeezes to (0.748, 0.67), a fit; on the piece to (0.366, 0.321): below the bound, so the pick must not take it (it was taken, and
        # drawn at worst 0.321 with no `unbound`).
        import import_letsgo_rooms as R
        e = ([0, 524.3], [0, 70], [0, 286.6])
        self.assertTrue(R.squeeze(e, 0, (3.92, 1.92))[2])
        sx, sz, fits = R.squeeze_every(e, 0, (3.92, 1.92), [(1.92, 0.92)])
        self.assertEqual((round(sx, 3), round(sz, 3), fits), (0.366, 0.321, False))
        # the same part on pieces that all fit stays a fit
        self.assertTrue(R.squeeze_every(e, 0, (3.92, 1.92), [(3.92, 1.92)])[2])

    def test_rc19_a_joined_piece_is_counted_on_the_cells_of_every_touching_pair(self):
        # SS Anne's kitchen food joins the counter (RC-13): the pick checks it on the touching cells of each pair, and so does its counted squeeze.
        import import_letsgo_rooms as R
        # two foods, each touching a counter: a pair 3 x 2 and a smaller pair 1 x 2
        groups = {"food": [{(0, 0), (1, 0)}, {(8, 0)}], "counter": [{(0, 1), (1, 1), (2, 1)}, {(8, 1)}], "stove": [{(5, 5)}]}
        self.assertEqual(R.touching_pairs(groups, "food", "counter"), [(3, 2), (1, 2)])
        self.assertEqual(R.neighbours(groups, "food", "counter"), (3, 2))
        e = ([0, 200], [0, 80], [0, 200])   # 2.0 x 2.0 cells of part
        sx, sz, fits = R.squeeze_pairs(e, 0, groups, "food", "counter")
        self.assertEqual((round(sx, 3), round(sz, 3), fits), (0.5, 1.0, True))
        e = ([0, 300], [0, 80], [0, 200])   # 3.0 wide: the 1 x 2 pair squeezes it to 0.333: not a fit, though it fits the first pair whole
        self.assertTrue(R.squeeze(e, 0, (3, 2))[2])
        self.assertEqual(R.squeeze_pairs(e, 0, groups, "food", "counter")[2], False)
        with self.assertRaisesRegex(KeyError, "no piece of the two touches"):
            R.squeeze_pairs(e, 0, groups, "food", "stove")

    def test_rc19_a_pinned_joined_piece_is_checked_on_the_cells_of_every_touching_pair(self):
        # The one pinned joined piece the release holds is PalletTown_PlayersHouse_2F's PC (joins the desk): D-505 keeps or drops a pinned piece by
        # its squeeze, and a joined one is laid over each touching pair, so it is checked on those cells (not on its own sizes alone).
        import import_letsgo_rooms as R
        groups = {"food": [{(0, 0), (1, 0)}, {(8, 0)}], "counter": [{(0, 1), (1, 1), (2, 1)}, {(8, 1)}]}
        e = ([0, 300], [0, 80], [0, 200])   # 3.0 wide: whole on the 3 x 2 pair, a third of its width on the 1 x 2 pair
        self.assertEqual(R.pin_worst(e, 0, [(3, 2)], groups, "food", None), 1.0)
        self.assertEqual(round(R.pin_worst(e, 0, [(3, 2)], groups, "food", "counter"), 3), 0.333)
        self.assertLess(R.pin_worst(e, 0, [(3, 2)], groups, "food", "counter"), 0.5)
        with self.assertRaisesRegex(KeyError, "no piece of the two touches"):
            R.pin_worst(e, 0, [(3, 2)], {"food": [{(0, 0)}], "stove": [{(5, 5)}]}, "food", "stove")

    def test_the_pinned_rooms_are_the_released_rooms(self):
        # RC-24: the rooms in room-plans-released.json and the rooms rooms.json flags "released" are the same rooms, by name,
        # and each pinned piece names its part (and a fitted size unless it is drawn with another).
        pinned = load("room-plans-released.json")["rooms"]
        flagged = sorted(r["map"] for r in load("rooms.json")["rooms"] if r.get("released"))
        self.assertEqual(sorted(pinned), flagged)
        for name, entry in pinned.items():
            for kind, piece in entry["pieces"].items():
                self.assertIn(":", piece["source"], (name, kind))
                self.assertTrue("size" in piece or "joined_into" in piece, (name, kind))

    def test_bl3260_a_released_pc_is_a_computer_never_the_rooms_scene_set(self):
        # BL-3260: 0.10.9 and 0.10.10 shipped the Centers' ground-floor PC as com_pc_obj (a blue crate or a white seat: no
        # computer), and the pin kept it. A pinned PC names a real computer part (pc01...), never com_pc_obj.
        pinned = load("room-plans-released.json")["rooms"]
        seen = 0
        for name, entry in pinned.items():
            piece = entry["pieces"].get("PC")
            if piece:
                seen += 1
                self.assertNotIn("com_pc_obj", piece["source"], name)
                self.assertIn("pc01", piece["source"], name)
        self.assertGreaterEqual(seen, 3)

    def test_a_part_of_two_mirror_twins_gives_each_machine_its_half_without_the_tubes_that_join_them(self):
        # BILL's machine (0.12.0): one part holds both pods and the tubes between them; one twin is the pod, the lamp's material left out.
        R = self.R

        def tri(x0, x1, material):
            cols = {0: [(x0, 0., 0.), (x1, 0., 0.), (x1, 1., 0.), (x0, 1., 0.)]}
            return [(material, (0, 1, 2), cols, None), (material, (0, 2, 3), cols, None)] * 2   # four triangles: not a stray bit
        mdl = R.Model.__new__(R.Model)
        mdl.lump_cache, mdl.objects, mdl.m = {}, {}, {"materials": [{"name": "body"}, {"name": "lamp"}], "bones": [{"name": "ma"}]}
        parts = tri(0, 100, 0) + tri(40, 60, 1) + tri(110, 150, 0) + tri(170, 230, 0) + tri(250, 290, 0) + tri(300, 400, 0) + tri(340, 360, 1)
        mdl.triangles = lambda bones, drop=(): parts
        self.assertAlmostEqual(mdl.twin_cut(0), 200.0)
        low = lambda tris: {min(p[0] for p in t[2][0]) for t in tris}
        self.assertEqual(low(mdl.half(0, "left", 200.0)), {0, 40, 110}, "the tube at the mirror plane (170..230) is neither twin's")
        self.assertEqual(low(mdl.half(0, "right", 200.0)), {250, 300, 340})
        self.assertEqual({t[0] for t in mdl.half(0, "left", 200.0, only=("lamp",))}, {1})
        self.assertEqual({t[0] for t in mdl.half(0, "left", 200.0, leave=("lamp",))}, {0})

    def test_a_tables_glass_top_is_one_piece_with_its_base(self):
        # The Safari Office's table (s001r01/s001r0101_00): t002pc01_table01_base_N and ..._glass_N are two bones of one parent. The
        # pick drew the base alone; the candidates now hold the pair as one part named by both, and the other copy stays a rival.
        import tempfile
        R = self.R
        names = ["root", "alpha__group", "t002pc01_table01_glass_1", "t002pc01_table01_base_1", "t002pc01_table01_glass_5", "t002pc01_table01_base_5"]
        with tempfile.TemporaryDirectory() as romfs:
            os.makedirs(os.path.join(romfs, "bin", "field", "model", "s001r01"))
            open(os.path.join(romfs, "bin", "field", "model", "s001r01", "s001r0101_00.gfbmdl"), "wb").close()
            real = R.gfbmdl.load
            R.gfbmdl.load = lambda data: {"bones": [{"name": n, "parent": -1 if i == 0 else (0 if i == 1 else 1)} for i, n in enumerate(names)], "groups": [], "meshes": [], "materials": []}
            try:
                mdl = R.Model(romfs, "s001r01/s001r0101_00")
            finally:
                R.gfbmdl.load = real

        def box(x0, x1, y0, y1):
            cols = {0: [(x0, y0, 0.0), (x1, y0, 0.0), (x1, y1, 50.0)]}
            return [(0, (0, 1, 2), cols, [(0.0, 1.0, 0.0)] * 3)]
        parts = {2: box(0, 100, 43, 43), 3: box(-5, 105, 0, 43), 4: box(500, 600, 43, 43), 5: box(495, 605, 0, 43)}
        mdl.triangles = lambda bones, drop=(): [t for b in bones for t in (mdl.objects[b][1] if b in mdl.objects else parts.get(b, []))]
        found = mdl.candidates(["table"], False)
        self.assertEqual([mdl.name(o) for _, o, _ in found],
                         ["t002pc01_table01_base_1,t002pc01_table01_glass_1", "t002pc01_table01_base_5,t002pc01_table01_glass_5"])
        self.assertEqual([e[1] for _, _, e in found], [(0, 43), (0, 43)])
        self.assertEqual([len(mdl.triangles([o])) for _, o, _ in found], [2, 2])

    def test_half_leaves_out_a_piece_that_crosses_the_plane_and_keeps_one_that_lies_beside_it(self):
        # twins-pieces: `half` leaves out what CROSSES the plane (a tube), no longer what lies within 60 units of it: a piece 30 units short of the plane is its twin's.
        R = self.R

        def tri(x0, x1):
            cols = {0: [(x0, 0., 0.), (x1, 0., 0.), (x1, 1., 0.), (x0, 1., 0.)]}
            return [(0, (0, 1, 2), cols, None), (0, (0, 2, 3), cols, None)] * 2
        mdl = R.Model.__new__(R.Model)
        mdl.lump_cache, mdl.objects, mdl.m = {}, {}, {"materials": [{"name": "body"}], "bones": [{"name": "ma"}]}
        parts = tri(0, 100) + tri(150, 190) + tri(170, 230) + tri(210, 250) + tri(300, 400)
        mdl.triangles = lambda bones, drop=(): parts
        low = lambda tris: {min(p[0] for p in t[2][0]) for t in tris}
        self.assertEqual(low(mdl.half(0, "left", 200.0)), {0, 150}, "170..230 crosses the plane: neither twin's")
        self.assertEqual(low(mdl.half(0, "right", 200.0)), {210, 300})

    def test_a_part_that_is_only_two_mirror_twins_offers_each_twin(self):
        # 0.20.0 rooms-kanto-rest: the Saffron gates' one counter part (counter02, counter03) holds both long side counters. A part
        # whose pieces all lie off the mirror plane, the same number of triangles each side over outlines of one size, gives its two
        # twins as candidates of their own; a tube that crosses the plane between the twins (BILL's machine) belongs to neither twin; with a piece off the plane that crosses it, or one side larger, it gives none.
        R = self.R

        def tri(x0, x1):
            cols = {0: [(x0, 0., 0.), (x1, 0., 0.), (x1, 1., 2.), (x0, 1., 2.)]}
            return [(0, (0, 1, 2), cols, None), (0, (0, 2, 3), cols, None)] * 2   # four triangles: one piece

        def model(parts):
            mdl = R.Model.__new__(R.Model)
            mdl.lump_cache, mdl.objects, mdl.splits, mdl.extents = {}, {}, {}, {}
            mdl.m = {"materials": [{"name": "counter"}], "bones": [{"name": "counter02"}]}
            mdl.triangles = lambda bones, drop=(): [t for b in bones for t in (mdl.objects[b][1] if b in mdl.objects else parts)]
            return mdl
        mdl = model(tri(0, 100) + tri(20, 40) + tri(360, 380) + tri(300, 400))
        twins = mdl.twins(0)
        self.assertEqual([mdl.name(t) for t in twins], ["counter02#left", "counter02#right"])
        self.assertEqual([mdl.extent([t])[0] for t in twins], [(0, 100), (300, 400)])
        tube = model(tri(0, 100) + tri(20, 40) + tri(170, 230) + tri(360, 380) + tri(300, 400))   # BILL's machine: a tube on the plane joins the pods
        pods = tube.twins(0)
        self.assertEqual([tube.name(t) for t in pods], ["counter02#left", "counter02#right"])
        self.assertEqual([tube.extent([t])[0] for t in pods], [(0, 100), (300, 400)], "each twin without the tube that joins them")
        self.assertEqual(model(tri(0, 100) + tri(20, 40) + tri(190, 340) + tri(360, 380) + tri(300, 400)).twins(0), [], "a piece off the plane that crosses it is no tube")
        self.assertEqual(model(tri(0, 100) + tri(20, 40) + tri(40, 360) + tri(360, 380) + tri(300, 400)).twins(0), [], "a wide body centred on the plane reaches into the twins: no tube")
        self.assertEqual(model(tri(0, 100) + tri(20, 40) + tri(360, 380) + tri(300, 400) + tri(390, 400)).twins(0), [], "one side holds more")
        self.assertEqual(model(tri(0, 100) + tri(20, 40) + tri(360, 380) + tri(290, 400)).twins(0), [], "one side is wider")

    def test_a_part_of_twins_joined_by_a_tube_whose_left_half_only_shares_a_vertex_with_the_plane_piece_still_gives_its_twins(self):
        # The pod part's shape (twin_cut 200): the tube's right piece reaches the plane, the left piece ends just left of it and only shares vertex positions with it. Before the rule the left
        # piece counted as a twin piece (16 triangles on the left, 8 on the right: no twins); by the rule both tube pieces are the joint and the sides hold 8 and 8.
        R = self.R

        def tri(x0, x1, n=4, z=0.):
            cols = {0: [(x0, 0., z), (x1, 0., z), (x1, 1., z + 2), (x0, 1., z + 2)]}
            return [(0, (0, 1, 2), cols, None), (0, (0, 2, 3), cols, None)] * (n // 2)
        mdl = R.Model.__new__(R.Model)
        mdl.lump_cache, mdl.objects, mdl.splits, mdl.extents = {}, {}, {}, {}
        # (the twins' pieces lie at z 5 and the tube at z 0, so only the tube's two pieces share vertex positions, as in the real model)
        parts = tri(0, 100, z=5.) + tri(20, 40, z=5.) + tri(100, 199.9, 8) + tri(199.9, 300, 8) + tri(360, 380, z=5.) + tri(300, 400, z=5.)
        mdl.m = {"materials": [{"name": "counter"}], "bones": [{"name": "counter02"}]}
        mdl.triangles = lambda bones, drop=(): [t for b in bones for t in (mdl.objects[b][1] if b in mdl.objects else parts)]
        twins = mdl.twins(0)
        self.assertEqual([mdl.name(t) for t in twins], ["counter02#left", "counter02#right"])
        self.assertEqual([mdl.extent([t])[0] for t in twins], [(0, 100), (300, 400)])

    def test_the_sea_cottage_pod_part_is_2_867_wide_by_the_shared_vertex_rule_with_no_hand_number(self):
        # Route25_SeaCottage's pod part r025r0101_ma01 (the twin probe of 12-13, kanto1/twinprobe22/pieces.txt): the mirror plane is at 720.943; exactly ONE piece reaches it (720.943..796.811, 36 triangles)
        # and exactly ONE other piece shares a vertex position with it (the tube's left half, 645.075..720.943, 36 triangles); no body piece and no end wall does. The joint is those two pieces by that
        # rule alone: without it the left twin took the tube's left half (358.4..720.9 = 3.625 wide) and not the 2.867 the release shipped. (Here the pieces carry the probe's x numbers; the
        # end walls and bodies have other y/z than the tube, as the real model's have.)
        R = self.R

        def tri(x0, x1, n=4, z=0.):
            cols = {0: [(x0, 0., z), (x1, 0., z), (x1, 1., z + 2), (x0, 1., z + 2)]}
            return [(0, (0, 1, 2), cols, None), (0, (0, 2, 3), cols, None)] * (n // 2)

        def model(parts, key="r025r01/r025r0101_00"):
            mdl = R.Model.__new__(R.Model)
            mdl.lump_cache, mdl.objects, mdl.splits, mdl.extents = {}, {}, {}, {}
            mdl.key = key
            mdl.m = {"materials": [{"name": "machine"}], "bones": [{"name": "r025r0101_ma01"}]}
            mdl.triangles = lambda bones, drop=(): [t for b in bones for t in (mdl.objects[b][1] if b in mdl.objects else parts)]
            return mdl
        pod = (tri(358.4, 625.4, z=10.) + tri(627.5, 645.1, 8, z=20.) + tri(645.1, 645.1, 2, z=50.) + tri(645.1, 720.9, 8) + tri(720.9, 796.8, 8) + tri(796.8, 796.8, 2, z=50.)
               + tri(796.8, 814.4, 8, z=100.) + tri(800.0, 1083.5, z=30.) + tri(1083.5, 1083.5, 2, z=50.))
        width = lambda tris: (max(t[2][0][v][0] for t in tris for v in t[1]) - min(t[2][0][v][0] for t in tris for v in t[1])) / 100
        mdl = model(pod)
        cut = mdl.twin_cut(0)
        self.assertAlmostEqual(cut, (358.4 + 1083.5) / 2, 6)
        pieces = mdl.pieces_of(0)
        joint = R.Model.joint_pieces(pieces, cut)
        self.assertEqual(sorted((lo, hi, len(g)) for g, cx, lo, hi in pieces if id(g) in joint), [(645.1, 720.9, 8), (720.9, 796.8, 8)], "the tube's two pieces and nothing else")
        self.assertAlmostEqual(width(mdl.half(0, "left", cut)), 2.867, 3, "the left pod is the shipped 2.867 wide")
        self.assertAlmostEqual(width(mdl.half(0, "right", cut)), 2.867, 3, "and the right pod too")
        self.assertEqual(len(mdl.half(0, "left", cut)), 4 + 8 + 2, "the pod's end wall at 645.1 is kept (as the shipped import kept it); only the tube's pieces go")
        # One step, by position: an end wall that DOES share the tube's left half's positions (same y/z) shares with a piece that does not reach the plane, so it stays a pod piece.
        near = model(tri(358.4, 625.4, z=10.) + tri(645.1, 645.1, 2) + tri(645.1, 720.9, 8) + tri(720.9, 796.8, 8) + tri(796.8, 796.8, 2, z=50.) + tri(800.0, 1083.5, z=30.))
        npieces = near.pieces_of(0)
        self.assertNotIn((645.1, 645.1), [(lo, hi) for g, cx, lo, hi in npieces if id(g) in R.Model.joint_pieces(npieces, near.twin_cut(0))], "one step: sharing with the tube's left half is not sharing with the plane")
        # Route 11's binoculars part (r011g0102, plane 8201.8, pieces end 8016.5 / start 8387.1) has no piece on the plane: no joint, as before
        bino = model(tri(7955.5, 8016.5, 8) + tri(8387.1, 8448.1, 8), key="r011g01/r011g0102_00")
        cut11 = bino.twin_cut(0)
        self.assertEqual(R.Model.joint_pieces(bino.pieces_of(0), cut11), set())
        self.assertAlmostEqual(width(bino.half(0, "left", cut11)), 0.61, 3)
        self.assertAlmostEqual(width(bino.half(0, "right", cut11)), 0.61, 3)

    def test_the_real_sea_cottage_pod_part_joint_is_the_two_tube_pieces_the_probe_found(self):
        # The same rule on the real model (needs your own Let's Go files): exactly two pieces, 645.0751953125..720.9429931640625 and 720.9429931640625..796.810791015625, 36 triangles each.
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "r025r01")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        mdl = self.R.Model(romfs, "r025r01/r025r0101_00")
        bone = next(i for i in range(len(mdl.m["bones"])) if mdl.name(i) == "r025r0101_ma01")
        cut = mdl.twin_cut(bone)
        self.assertEqual(cut, 720.9430084228516)
        pieces = mdl.pieces_of(bone)
        joint = self.R.Model.joint_pieces(pieces, cut)
        self.assertEqual(sorted((lo, hi, len(g)) for g, cx, lo, hi in pieces if id(g) in joint), [(645.0751953125, 720.9429931640625, 36), (720.9429931640625, 796.810791015625, 36)])
        width = lambda tris: (max(t[2][0][v][0] for t in tris for v in t[1]) - min(t[2][0][v][0] for t in tris for v in t[1])) / 100
        self.assertAlmostEqual(width(mdl.half(bone, "left", cut)), 2.867, 3)

    def test_the_spin_and_stop_tiles_name_the_panels_of_the_room(self):
        t = load("room-kinds.json")["kinds"]
        self.assertTrue(t["spin arrow"]["panel"].startswith("panel_"))
        self.assertTrue(t["stop pad"]["panel"].startswith("panel_"))

    def test_the_deck_rail_is_hung_on_sea_and_railing_edges_where_the_model_has_none(self):
        # Deck rule 2 (D-699 kept): a walkable cell's side toward a sea or a railing cell is hung, unless the model's own rail runs along that edge
        # (a sample of it within RAIL_ON of the edge's middle) or a piece of the plan's stands there. The model's rail is tested as the rail itself
        # (a line of samples), never as the hull of its ring: the edge inside the ring but away from the rail is hung.
        import import_letsgo_rooms as r
        walk = {(2, 1), (20, 1), (7, 0), (10, 5)}
        kinds = {(2, 2): "sea", (20, 2): "sea", (7, 1): "railing", (10, 6): "ship hull", (9, 5): "sea", (3, 1): "sea"}
        at = kinds.get
        # the model's rail as a RING (a closed loop of samples, x 0..4 by z 0..2, 4 samples to a cell): the edge (2, 1) -> (2, 2) lies on its z = 2 side and is not
        # hung; the edge (7, 0) -> (7, 1) lies inside no ring side's reach and is hung; no sample is near (20, 2), so that is hung too
        ring = ([(x / 4, 2.0) for x in range(0, 17)] + [(x / 4, 0.0) for x in range(0, 17)] + [(0.0, z / 4) for z in range(0, 9)] + [(4.0, z / 4) for z in range(0, 9)])
        self.assertEqual(r.rail_edges(walk, set(), at, ring), [[7, 0, 2], [2, 1, 1], [20, 1, 2], [10, 5, 3]],
                         "the edge the model's rail runs along is not hung; the edge (2, 1) -> (3, 1) lies inside the ring's hull, away from its rail, and is hung; hull is no rail edge")
        self.assertEqual(r.rail_edges({(0, 0)}, set(), lambda c: "edge of the map" if c[0] < 0 else None, []), [[0, 0, 3]],
                         "a side toward the map's edge (no cell at all) is hung, as before")
        self.assertEqual(len(r.rail_edges(walk, set(), at, [])), 5, "no rail of its own: every sea or railing edge is hung")
        self.assertEqual(r.rail_edges(walk, {(20, 2)}, at, ring), [[7, 0, 2], [2, 1, 1], [10, 5, 3]], "a piece of the plan's is never hung")

    def test_a_rail_sample_runs_along_the_whole_triangle_edge(self):
        import tempfile
        import gf2glb
        import import_letsgo_rooms as r
        g = gf2glb.GLB()
        pos = [(0.0, 0.0, 0.0), (400.0, 0.0, 0.0), (0.0, 0.0, 10.0)]
        g.j["meshes"].append(dict(name="m", primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)))]))
        g.j["nodes"].append(dict(name="m", mesh=0))
        g.j["scenes"][0]["nodes"] = [0]
        for k in ("textures", "images"):
            if not g.j[k]:
                del g.j[k]
        path = os.path.join(tempfile.mkdtemp(), "x.glb")
        g.save(path)
        pts = r.rail_points(path, [0], 0.01)
        self.assertEqual(sorted(p for p in pts if p[1] == 0.0), [(k / 4, 0.0) for k in range(17)], "a 4 cell run has a sample every RAIL_STEP, not only its two ends")
        self.assertIn((2.0, 0.0), pts)


class CounterCorner(unittest.TestCase):
    """The v0.19.1 Setup stop (CeladonCity_DepartmentStore_3F): a counter round a corner needs its straight bar only when the game draws it.
    A made-up room on a made-up counter piece, through the importer's own counter_bars and room_cover.straight_run."""

    @staticmethod
    def box_glb(folder, name, w, h, d):
        """A counter piece: one box w x h x d (metres), standing on the floor, centred on x and z, with its indices (as the importer writes)."""
        import gf2glb
        g = gf2glb.GLB()
        x, z = w / 2, d / 2
        pos = [(sx * x, y, sz * z) for y in (0.0, h) for sx in (-1, 1) for sz in (-1, 1)]
        faces = [(0, 1, 3), (0, 3, 2), (4, 6, 7), (4, 7, 5), (0, 4, 5), (0, 5, 1), (2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 5, 7), (1, 7, 3)]
        idx = [i for f in faces for i in f]
        prim = dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)), indices=g.acc(idx, "SCALAR", comp=5125, target=34963))
        g.j["meshes"].append(dict(name="m", primitives=[prim]))
        g.j["nodes"].append(dict(name="m", mesh=0))
        g.j["scenes"][0]["nodes"] = [0]
        for k in ("textures", "images"):
            if not g.j[k]:
                del g.j[k]
        g.save(os.path.join(folder, name))

    def room(self, folder, size, unbound):
        """The 3F's counter as the plan lays it (an L: one row along z and one along x, each a `group` of the cut counter), its piece the
        made-up box; `unbound`: the piece was scaled whole below the squeeze bound (RC-19)."""
        self.box_glb(folder, "room_counter.glb", *size)
        laid = [dict(kind="counter", cells=[[0, 8], [0, 9], [0, 10]], group=[1.92, 3.92], side="east"),
                dict(kind="counter", cells=[[1, 10], [2, 10]], group=[1.92, 3.92], side="south")]
        art = {"path": "letsgo/rooms/room_counter.glb", "size": list(size)}
        if unbound:
            art["unbound"] = 0.19
        return laid, {"letsgo": "x", "pieces": {"counter": art}}

    def test_a_left_out_counter_needs_no_bar_and_a_drawn_one_round_a_corner_with_none_stops(self):
        import tempfile
        import import_letsgo_rooms as R  # needs the importer's own packages (lz4, Pillow)
        u = (4.826, 0.722, 3.597)          # the 3F's counter piece's size: a U, no straight slab within 1.6 across (straight_run cuts none)
        folder = tempfile.mkdtemp()
        # Left out (unbound, the room not released): the game draws no counter there (models.rs), so no corner: the import goes on.
        laid, entry = self.room(folder, u, unbound=True)
        self.assertTrue(R.left_out(entry["pieces"]["counter"], released=False))
        R.counter_bars("CeladonCity_DepartmentStore_3F", laid, entry, set(), folder, released=False)
        self.assertNotIn("run", entry["pieces"]["counter"])
        self.assertFalse(os.path.exists(os.path.join(folder, "room_counter_run.glb")))
        # The same piece in a released room: the game keeps it and draws it, so its open corner stops the import.
        laid, entry = self.room(folder, u, unbound=True)
        self.assertFalse(R.left_out(entry["pieces"]["counter"], released=True))
        with self.assertRaises(SystemExit) as stop:
            R.counter_bars("CeladonCity_DepartmentStore_3F", laid, entry, set(), folder, released=True)
        self.assertEqual(str(stop.exception), "rooms: CeladonCity_DepartmentStore_3F: the counter round a corner has no straight bar "
                         "(room_cover.straight_run cut none from room_counter.glb): its corner would stay open")
        # Drawn (fits within the bound) with no bar to cut: stops, named.
        laid, entry = self.room(folder, u, unbound=False)
        self.assertFalse(R.left_out(entry["pieces"]["counter"], released=False))
        with self.assertRaises(SystemExit) as stop:
            R.counter_bars("Some_Room", laid, entry, set(), folder, released=False)
        self.assertIn("rooms: Some_Room: the counter round a corner has no straight bar", str(stop.exception))
        # Drawn with a straight part: its bar is cut (the 0.8 slab round the middle of its long side, as deep and high as the piece).
        laid, entry = self.room(folder, (2.0, 0.7, 0.6), unbound=False)
        R.counter_bars("Some_Room", laid, entry, set(), folder, released=False)
        self.assertEqual(entry["pieces"]["counter"]["run"], {"path": "letsgo/rooms/room_counter_run.glb", "size": [0.8, 0.7, 0.6]})
        # A left-out counter with no corner but blocking cells to cover keeps the old path: a bar where one can be cut, no stop where none.
        laid, entry = self.room(folder, u, unbound=True)
        R.counter_bars("Some_Room", [dict(laid[0], group=None)], entry, {"counter"}, folder, released=False)
        self.assertNotIn("run", entry["pieces"]["counter"])

    def test_every_standing_kind_with_cells_to_cover_gets_its_straight_bar_not_only_the_counter(self):
        """furn-fill-true-size (C i): a machine or a plant with fill cells is laid along a run by its bar, never by one piece stretched or crushed."""
        import tempfile
        import import_letsgo_rooms as R
        folder = tempfile.mkdtemp()
        self.box_glb(folder, "room_machine.glb", 2.0, 0.7, 0.6)
        entry = {"letsgo": "x", "pieces": {"machine": {"path": "letsgo/rooms/room_machine.glb", "size": [2.0, 0.7, 0.6]}}}
        R.counter_bars("Some_Room", [], entry, {"machine"}, folder, released=False)
        self.assertEqual(entry["pieces"]["machine"]["run"], {"path": "letsgo/rooms/room_machine_run.glb", "size": [0.8, 0.7, 0.6]})
        # a kind with no cells to cover gets none
        entry = {"letsgo": "x", "pieces": {"machine": {"path": "letsgo/rooms/room_machine.glb", "size": [2.0, 0.7, 0.6]}}}
        R.counter_bars("Some_Room", [], entry, set(), folder, released=False)
        self.assertNotIn("run", entry["pieces"]["machine"])


    def test_a_piece_laid_whole_inside_its_one_cell_makes_no_bare_cell_however_small_its_share(self):
        """furn-fill-true-size (C ii): the telephone stands at its true size on its cell, a share under BARE_BELOW; no second copy is laid over it."""
        import room_cover
        art = {"path": "letsgo/rooms/phone.glb", "size": [0.3, 0.5, 0.2], "squeeze": [1.0, 1.0]}
        plan = [dict(kind="telephone", cells=[[3, 3]], side="south")]
        entry = {"pieces": {"telephone": art}}
        kinds = {"telephone": {"class": "piece"}}
        old = room_cover.piece_cover
        room_cover.piece_cover = lambda *a, **k: {(3, 3): 0.04}
        try:
            self.assertEqual(self.bare(room_cover, plan, entry, kinds), {})
            art["size"] = [1.8, 0.5, 0.9]       # a piece wider than its cell is not laid whole in it: its low share stays bare
            self.assertEqual(self.bare(room_cover, plan, entry, kinds), {(3, 3): ("telephone", 0.04)})
        finally:
            room_cover.piece_cover = old

    @staticmethod
    def bare(room_cover, plan, entry, kinds):
        old = room_cover.blocked_cells
        room_cover.blocked_cells = lambda m: {(3, 3)}
        try:
            return room_cover.bare_cells({}, plan, entry, kinds, "", released=False)
        finally:
            room_cover.blocked_cells = old


class FrameCounterBar(unittest.TestCase):
    """The gatehouse counters: the Route 12 gate's counter and the Celadon Department Store 1F's are frames (a front bar and parts behind
    it), whose slab round the middle is wider than one bar: room_cover.straight_run cuts the front bar, so the game draws the counter it
    leaves out (RC-19) with its own bar, not with blocks (models.rs left_out_bar, presentation.rs spawn_fill). A slab within one bar is
    cut whole as before, and a solid piece too wide for a bar still has none."""

    @staticmethod
    def boxes_glb(path, boxes):
        """A piece of boxes (x0, x1, z0, z1, h), standing on the floor."""
        import gf2glb
        g = gf2glb.GLB()
        pos, idx = [], []
        faces = [(0, 1, 3), (0, 3, 2), (4, 6, 7), (4, 7, 5), (0, 4, 5), (0, 5, 1), (2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 5, 7), (1, 7, 3)]
        for x0, x1, z0, z1, h in boxes:
            base = len(pos)
            pos += [(x, y, z) for y in (0.0, h) for x in (x0, x1) for z in (z0, z1)]
            idx += [base + i for f in faces for i in f]
        prim = dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)), indices=g.acc(idx, "SCALAR", comp=5125, target=34963))
        g.j["meshes"].append(dict(name="m", primitives=[prim]))
        g.j["nodes"].append(dict(name="m", mesh=0))
        g.j["scenes"][0]["nodes"] = [0]
        for k in ("textures", "images"):
            if not g.j[k]:
                del g.j[k]
        g.save(path)

    def test_a_frame_counter_is_cut_its_front_bar(self):
        import tempfile
        import room_cover
        folder = tempfile.mkdtemp()
        src, dst = os.path.join(folder, "frame.glb"), os.path.join(folder, "frame_run.glb")
        # The Route 12 gate's counter, as a frame: a front bar 8 long and 0.57 deep at the front (+z), a part behind it 3.7 away.
        self.boxes_glb(src, [(-4.0, 4.0, 3.13, 3.7, 0.65), (-0.3, 0.3, -3.7, -1.5, 0.65)])
        self.assertEqual([round(v, 3) for v in room_cover.straight_run(src, dst)], [0.8, 0.65, 0.57], "the front bar")
        # One bar: cut whole, as before.
        self.boxes_glb(src, [(-1.0, 1.0, -0.3, 0.3, 0.7)])
        self.assertEqual([round(v, 3) for v in room_cover.straight_run(src, dst)], [0.8, 0.7, 0.6])
        # A solid piece too deep for one bar (the Celadon Department Store 3F's U as a box): none, as before.
        self.boxes_glb(src, [(-2.413, 2.413, -1.8, 1.8, 0.722)])
        self.assertIsNone(room_cover.straight_run(src, dst))


class TurnedGroups(unittest.TestCase):
    """BUG-a9d0ae7c, RC-11k: the importer measures the kind's one piece over every later group that is the first group turned, turned the
    same, as the game lays it (room_cover.turned_groups, rooms.rs whole_side). Read from the plans the game lays (room-plans.json)."""

    def test_the_second_c_shaped_counter_is_the_first_turned_a_half(self):
        import room_cover
        plans = load("room-plans.json")["rooms"]
        for name in ("UndergroundPath_EastEntrance", "UndergroundPath_NorthEntrance", "UndergroundPath_SouthEntrance", "UndergroundPath_WestEntrance"):
            plan = plans[name]
            first = next(p for p in plan if p["kind"] == "counter" and p.get("group"))
            self.assertEqual(first["side"], "south", name)
            self.assertEqual([(sorted(g), side) for g, side in room_cover.turned_groups(plan, first)],
                             [([(9, 3), (9, 6), (10, 3), (10, 4), (10, 5), (10, 6)], "north")], name)
        # Silph Co. 3F's two machines are one shape: the second is no turned group, it keeps its own side.
        plan = plans["SilphCo_3F"]
        self.assertEqual(room_cover.turned_groups(plan, next(p for p in plan if p["kind"] == "machine" and p.get("group"))), [])
        # A quarter turn: an L facing south, and the same L turned a quarter (as the piece's yaw turns it, south to west).
        laid = [dict(kind="desk", cells=[[0, 0], [0, 1], [1, 1]], group=[1.92, 1.92], side="south"),
                dict(kind="desk", cells=[[6, 0], [5, 0], [5, 1]], group=[1.92, 1.92], side="south")]
        self.assertEqual([(sorted(g), side) for g, side in room_cover.turned_groups(laid, laid[0])], [([(5, 0), (5, 1), (6, 0)], "west")])


class DrawnFirst(unittest.TestCase):
    def test_the_rooms_that_take_the_drawn_piece_first_are_rooms_of_rooms_json_and_none_is_pinned(self):
        """D-903: the rule "a piece the room draws before one it leaves out" is for the rooms this row builds only: each is a room of rooms.json, and none is
        a pinned (shipped) room."""
        rooms = {r["map"] for r in load("rooms.json")["rooms"]}
        pinned = set(load("room-plans-released.json")["rooms"])
        try:
            import import_letsgo_rooms as R  # needs the importer's own packages
        except ImportError as e:
            self.skipTest(str(e))
        self.assertEqual(len(R.DRAWN_FIRST), 6)
        # the recipe row rooms-kanto-rest names the same rooms in its `rooms_built` (as the map ids of the world)
        import scenery_kinds
        table = scenery_kinds.recipe_table()
        if table is not None:
            import re
            row = next(r for g in table["recipes"] for r in g.get("rows", []) if r.get("id") == "rooms-kanto-rest")
            self.assertEqual(sorted(re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", n).replace("__", "_").lower() for n in R.DRAWN_FIRST), sorted(row["rooms_built"]))
        for name in R.DRAWN_FIRST:
            self.assertIn(name, rooms, name)
            self.assertNotIn(name, pinned, name)


    def test_the_six_shipped_rooms_take_the_rule_and_a_flat_frame_is_never_the_way_up_it_draws(self):
        """rooms-drawn-piece-first-changes-six-ship: the six shipped rooms whose picks the rule changes (job k1-r798-rooms2's PICKDIFF) are named, each a room of
        rooms.json. Seven of the eight changes are right (a slot machine, a fountain, plants, boxes, a computer drawn at its own size instead of scaled to nothing);
        the eighth, Silph Co's 2F stairs turning into the flat kaidan_frame1, is not: a candidate that is not a way up is never "drawn", whatever its scale."""
        rooms = {r["map"] for r in load("rooms.json")["rooms"]}
        import import_letsgo_rooms as R  # the importer needs its own packages: a missing one fails here, it is not skipped
        six = ["CeladonCity_GameCorner", "SilphCo_1F", "SilphCo_2F", "SilphCo_3F", "SilphCo_4F", "SilphCo_8F"]
        self.assertEqual(sorted(R.DRAWN_FIRST_SHIPPED), sorted(six))
        for name in six:
            self.assertIn(name, rooms, name)
            self.assertNotIn(name, R.DRAWN_FIRST, name)
        for name in six:
            # a piece drawn at its own size (a plant, the slot machine, the boxes, the computer, the fountain) is drawn; one the room leaves out is not
            self.assertTrue(R.is_drawn_first(name, True, True), name)
            self.assertFalse(R.is_drawn_first(name, True, False), name)
        # Silph Co 2F stairs: kaidan_frame1 (scale 1.0, so the room would draw it) is no way up; the way up the room keeps is not drawn either way
        self.assertFalse(R.is_drawn_first("SilphCo_2F", False, True))
        # a room that takes neither list keeps its nearest pick as shipped: no name outside both lists takes the rule
        for name in R.DRAWN_FIRST:
            self.assertTrue(R.takes_the_rule(name), name)
        outside = sorted(rooms - set(R.DRAWN_FIRST) - set(R.DRAWN_FIRST_SHIPPED))
        self.assertTrue(outside)
        for name in outside:
            self.assertFalse(R.takes_the_rule(name), name)
            self.assertFalse(R.is_drawn_first(name, True, True), name)
        # the pick loop's ordering (`takes_over`): in a room that takes the rule a drawn piece replaces a held piece that is not drawn, however
        # much dearer it is; a held drawn piece is never replaced by one that is not drawn, however much nearer; of two alike the lower cost wins
        room = six[0]
        self.assertTrue(R.takes_over(room, 9.0, True, 1.0, False))
        self.assertFalse(R.takes_over(room, 1.0, False, 9.0, True))
        self.assertTrue(R.takes_over(room, 1.0, True, 9.0, True))
        self.assertFalse(R.takes_over(room, 9.0, True, 1.0, True))
        self.assertTrue(R.takes_over(room, 1.0, False, 9.0, False))
        # every other room keeps the plain lower cost as shipped, whatever "drawn" says
        self.assertTrue(R.takes_over(outside[0], 1.0, False, 9.0, True))
        self.assertFalse(R.takes_over(outside[0], 9.0, True, 1.0, False))


class RoomWater(unittest.TestCase):
    """stills10-cerulean-gym-no-pool: the room's own water is the largest part named water whose triangles are of a water material (Misty's pool:
    t004gym01_00's water_01 of water_com); a part named water of another material, or none, gives none."""

    class Stub:
        """A model as the importer reads one: bones, materials (a water one has FieldWaterShader01 and its own maps, as t004gym01_00's water_com)."""
        def __init__(self, bones, mats, tris, colors=None):
            water = {"shader": "FieldWaterShader01", "maps": [("WaterNetTex02", 0), ("NormalMap", 1), ("WaterNetTex01", 2)]}
            self.m = {"bones": [{"name": b} for b in bones], "textures": ["sea04_com", "sea01_com_n", "sea02_com"],
                      "materials": [{"name": n, "colors": dict(colors or {}), **(water if n == "water_com" else {"shader": "x", "maps": []})} for n in mats]}
            self._tris = tris
            self.key = "t004gym/t004gym01_00"

        def surface(self, word):
            return next((i for i, b in enumerate(self.m["bones"]) if word in b["name"]), None)

        def triangles(self, bones):
            return [(mi, (0, 1, 2), {}, None) for b, mi in self._tris if b in bones]

    def test_the_water_part_of_a_water_material_is_the_rooms_water(self):
        import tempfile
        import import_letsgo_rooms as r
        with tempfile.TemporaryDirectory() as tex:
            for n in ("sea04_com", "sea02_com"):
                open(os.path.join(tex, n + ".png"), "wb").close()
            pool = self.Stub(["gym_floor", "water_01"], ["floor01_01_t004gym", "water_com"], [(0, 0), (1, 1)])
            self.assertEqual(r.water_texture(pool, tex)[0], "sea02_com", "the water shader's first slot (WaterNetTex01), not the first map listed")
            dry = self.Stub(["gym_floor", "water_bottle"], ["floor01_01_t004gym", "bottle01"], [(0, 0), (1, 1)])
            self.assertEqual(r.water_texture(dry, tex), (None, None), "a part named water of no water material is no water")
            none = self.Stub(["gym_floor"], ["floor01_01_t004gym"], [(0, 0)])
            self.assertEqual(r.water_texture(none, tex), (None, None))

    def test_the_pool_is_coloured_by_the_materials_own_colours_and_stops_without_them(self):
        import import_letsgo_rooms as r
        # t004gym01_00's water_com, as the data reads it
        have = {"Base_Color1": (0.1536, 0.9909, 0.9715), "Base_Color2": (0.0292, 0.8917, 1.0000240802764893), "WaterNetTex01_Color": (0.9220, 0.9220, 0.9220)}
        pool = self.Stub(["gym_floor", "water_01"], ["floor01_01_t004gym", "water_com"], [(0, 0), (1, 1)], colors=have)
        self.assertEqual(r.water_colors(pool), ([0.0292, 0.8917, 1.0], [0.922, 0.922, 0.922]), "the body is Base_Color2, the net its own colour")
        for gone in ("Base_Color2", "WaterNetTex01_Color"):
            bare = self.Stub(["gym_floor", "water_01"], ["floor01_01_t004gym", "water_com"], [(0, 0), (1, 1)], colors={k: v for k, v in have.items() if k != gone})
            with self.assertRaises(SystemExit) as stop:
                r.water_colors(bare)
            self.assertIn(gone, str(stop.exception), "named")
            self.assertIn("t004gym/t004gym01_00", str(stop.exception))

    def test_the_rooms_water_record_holds_the_picture_the_cells_both_colours_and_the_source(self):
        import import_letsgo_rooms as r
        have = {"Base_Color1": (0.1536, 0.9909, 0.9715), "Base_Color2": (0.0292, 0.8917, 1.0), "WaterNetTex01_Color": (0.9220, 0.9220, 0.9220)}
        pool = self.Stub(["gym_floor", "water_01"], ["floor01_01_t004gym", "water_com"], [(0, 0), (1, 1)], colors=have)
        self.assertEqual(r.water_entry(pool, "letsgo/rooms/t004gym01_00_sea02_com.png", 6.0, "t004gym01_00:water_01"),
                         {"texture": "letsgo/rooms/t004gym01_00_sea02_com.png", "cells": 6.0, "color": [0.0292, 0.8917, 1.0],
                          "net_color": [0.922, 0.922, 0.922], "source": "t004gym01_00:water_01"})


class FloorSign(unittest.TestCase):
    """D-1107: Building metatiles 0x269 and 0x271 draw the second tileset's tiles (pokefirered data/tilesets/primary/building/metatiles.bin), and the
    only maps that use them are Silph Co.'s eleven floors, where those tiles are the floor sign plate: each floor's bg_event
    SilphCo_<n>F_EventScript_FloorSign stands on its 0x271 cell, under 0x269. The kind table names both "floor sign", a thing hung on the wall (they
    were listed with the purple-carpet stairs, so each floor planned a one-cell stairs in the wall): no stairs is planned or picked there."""

    FLOORS = ["SilphCo_%dF" % n for n in range(1, 12)]

    def test_the_kind_table_names_the_two_metatiles_a_floor_sign_hung_on_the_wall(self):
        t = load("room-kinds.json")
        rows = {(r["tileset"], i): r["kind"] for r in t["rows"] for i in r["ids"]}
        self.assertEqual((rows[("primary/building", "269")], rows[("primary/building", "271")]), ("floor sign", "floor sign"))
        self.assertEqual(t["kinds"]["floor sign"], {"class": "wall", "letsgo": ["plate"]})

    def test_only_silph_co_uses_them_and_each_floors_sign_stands_on_its_0x271(self):
        """The rule is the metatiles' own (no cell is listed): it holds because no other map draws them (world.json, the game's made data)."""
        import game_data
        world = json.load(open(game_data.data_file("world.json", PROTO), encoding="utf-8"))["maps"]
        users = {}
        for m in world:
            w = len(m["tiles"][0])
            for i, v in enumerate(m["cells"]):
                if m["tilesets"][0] == "primary/building" and v & 0x3FF in (0x269, 0x271):
                    users.setdefault(m["source"], []).append((i % w, i // w, v & 0x3FF))
        self.assertEqual(sorted(users), sorted(self.FLOORS))
        for m in (m for m in world if m["source"] in users):
            self.assertEqual(m["tilesets"], ["primary/building", "secondary/silph_co"], m["source"])
            signs = [tuple(s["at"]) for s in m["signs"] if s["script"] == m["source"] + "_EventScript_FloorSign"]
            self.assertEqual(len(signs), 1, m["source"])
            x, z = signs[0]
            self.assertEqual(sorted(users[m["source"]]), [(x, z - 1, 0x269), (x, z, 0x271)], m["source"])

    def test_the_plan_hangs_the_sign_on_the_wall_and_lays_no_stairs_there(self):
        """room-plans.json (rooms.rs plans_json, the plan the game lays): one floor sign on each floor, on the wall over both cells, facing the room;
        no other piece on its cell and no plain stairs piece left on the floor."""
        plans = load("room-plans.json")["rooms"]
        for name in self.FLOORS:
            signs = [p for p in plans[name] if p["kind"] == "floor sign"]
            self.assertEqual(len(signs), 1, name)
            x, z = signs[0]["cells"][-1]
            self.assertEqual((signs[0]["side"], signs[0]["cells"]), ("south", [[x, z - 1], [x, z]]), name)
            self.assertEqual([p["kind"] for p in plans[name] if [x, z] in p["cells"]], ["floor sign"], name)
            self.assertNotIn("stairs", {p["kind"] for p in plans[name]}, name)

    def test_each_floors_own_model_has_one_sign_plate_on_the_wall(self):
        """With your own Let's Go files: each floor's own Let's Go room (rooms.json) has exactly one part with the word of the kind ("plate": plate01),
        on the wall (its lowest point above the floor) and one cell wide within RC-11b's quarter, so the importer's first place (RC-3, the room's own
        model) holds the floor sign and nothing is borrowed."""
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not romfs:
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        import import_letsgo_rooms as R
        rooms = {r["map"]: r for r in load("rooms.json")["rooms"]}
        for name in self.FLOORS:
            mdl = R.Model(romfs, rooms[name]["letsgo"])
            found = mdl.candidates(load("room-kinds.json")["kinds"]["floor sign"]["letsgo"], False)
            self.assertEqual(len(found), 1, (name, [mdl.name(b) for _, b, _ in found]))
            _, bone, e = found[0]
            self.assertTrue(mdl.name(bone).startswith("plate01"), (name, mdl.name(bone)))
            self.assertGreater(e[1][0], 50.0, (name, e))
            self.assertTrue(0.75 <= (e[0][1] - e[0][0]) / R.UNIT <= 1.25, (name, e))

    def test_the_import_hangs_each_floors_own_plate_and_no_stairs_piece(self):
        """With a room import here (ROOMS_MANIFEST, else this clone's assets): each floor's floor sign is its own room's plate01, found in its own
        room, and no floor keeps a plain stairs piece (the kaidan_frame1 frame, a kaidan set, a borrowed flight)."""
        rooms = last_import()
        if not set(self.FLOORS) <= set(rooms):
            self.skipTest("the room import here did not make Silph Co.'s floors")
        for name in self.FLOORS:
            pieces = rooms[name]["pieces"]
            self.assertNotIn("stairs", pieces, name)
            sign = pieces["floor sign"]
            self.assertEqual(sign["found"], "own room", name)
            self.assertTrue(sign["source"].startswith(rooms[name]["letsgo"] + ":plate01"), (name, sign["source"]))


class StairsKindsFromPlanTest(unittest.TestCase):
    """D-965: the importer takes a stairs group's way from the plan (rooms.rs names a piece "stairs up" or "stairs down"), Rocket Hideout B1F's shape."""

    def made(self):
        up = {(10, 1), (10, 2), (10, 3), (11, 2)}
        down_a = {(18, 2), (18, 3), (19, 2), (19, 3)}
        down_b = {(16, 30), (16, 31), (17, 30), (17, 31)}
        kinds = {"stairs": (3, 4, True), "wall": (1, 1, False)}
        groups = {"stairs": [up, down_a, down_b], "wall": [{(0, 0)}]}
        tops = {"stairs": up | down_a | down_b | {(10, 0), (18, 1)}}
        laid = [{"kind": "stairs up", "cells": sorted(up), "side": "east", "size": [3.0, 4.0], "group": None},
                {"kind": "stairs down", "cells": sorted(down_a), "side": "west", "size": [2.0, 4.0], "group": None},
                {"kind": "stairs down", "cells": sorted(down_b), "side": "west", "size": [2.0, 4.0], "group": None}]
        return kinds, groups, tops, laid, up, down_a, down_b

    def test_each_group_takes_the_kind_its_plan_piece_has(self):
        import import_letsgo_rooms as R
        kinds, groups, tops, laid, up, down_a, down_b = self.made()
        R.stairs_kinds_from_plan(kinds, groups, tops, laid)
        self.assertNotIn("stairs", kinds)
        self.assertNotIn("stairs", groups)
        self.assertEqual(groups["stairs up"], [up])
        self.assertEqual(groups["stairs down"], [down_a, down_b])
        self.assertEqual(tops["stairs up"], up | {(10, 0)})
        self.assertEqual(tops["stairs down"], down_a | down_b | {(18, 1)})
        self.assertEqual((kinds["stairs up"], kinds["stairs down"], kinds["wall"]), ((3.0, 4.0, True), (2.0, 4.0, True), (1, 1, False)), "each way's size is its plan piece's own")

    def test_a_flight_the_plan_leaves_plain_stairs_stays_and_a_flight_in_two_ways_stops(self):
        import import_letsgo_rooms as R
        kinds, groups, tops, laid, up, down_a, down_b = self.made()
        R.stairs_kinds_from_plan(kinds, groups, tops, [p for p in laid if p["kind"] == "stairs up"])
        self.assertEqual(groups["stairs"], [down_a, down_b])
        self.assertEqual(groups["stairs up"], [up])
        self.assertIn("stairs", kinds)
        kinds, groups, tops, laid, up, down_a, down_b = self.made()
        laid.append({"kind": "stairs up", "cells": [[18, 2]], "side": "west", "size": [1.0, 1.0], "group": None})
        with self.assertRaises(ValueError):
            R.stairs_kinds_from_plan(kinds, groups, tops, laid)

    def test_the_real_plan_of_b1f_gives_each_flight_its_own_size_and_cells(self):
        """Rocket Hideout B1F's own plan (room-plans.json, written from rooms.rs): its three flights are named by the plan itself, one up and two down
        (the stair warps at (12,2), (17,2) and (15,30)); the importer's groups are the plan pieces' cells and each kind's size is the plan piece's own."""
        import json
        import import_letsgo_rooms as R
        plan = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "room-plans.json")))["rooms"]["RocketHideout_B1F"]
        flights = [p for p in plan if p["kind"].startswith("stairs")]
        self.assertEqual(sorted(p["kind"] for p in flights), ["stairs down", "stairs down", "stairs up"])
        cells = [{tuple(c) for c in p["cells"]} for p in flights]
        kinds, groups, tops = {"stairs": (9, 9, True)}, {"stairs": list(cells)}, {"stairs": set().union(*cells)}
        R.stairs_kinds_from_plan(kinds, groups, tops, flights)
        self.assertEqual((kinds["stairs up"], kinds["stairs down"]), ((3.0, 4.0, True), (2.0, 4.0, True)))
        # The flights' own cells, each the one its stair warp leads onto (FireRed: (12,2) 0x6D onto (11,2); (17,2) and (15,30) 0x6E onto (18,2) and (16,30)).
        self.assertEqual(sorted(sorted(g) for g in groups["stairs up"]), [[(10, 1), (10, 2), (10, 3), (11, 2), (11, 3)]])
        self.assertEqual(sorted(sorted(g) for g in groups["stairs down"]), [[(16, 30), (16, 31), (17, 30), (17, 31)], [(18, 2), (18, 3), (19, 2), (19, 3)]])
        self.assertNotIn("stairs", groups)

    def test_a_directed_kind_of_the_table_is_left_alone(self):
        import import_letsgo_rooms as R
        kinds = {"stairs down": (2, 3, False)}
        groups = {"stairs down": [{(1, 1)}]}
        R.stairs_kinds_from_plan(kinds, groups, {}, [{"kind": "stairs down", "cells": [[1, 1]], "side": "east", "size": [2.0, 3.0], "group": None}])
        self.assertEqual((kinds, groups), ({"stairs down": (2, 3, False)}, {"stairs down": [{(1, 1)}]}))


def synthetic_way_down(steps=6, run=60.0, drop=30.0, x0=0.0, x1=260.0, a=40.0, b=220.0, rail=25.0):
    """A flight of stairs going down as a Let's Go model holds one (the triangles `Model.triangles` gives): its top tread at the floor's height at
    z = 0, then `steps` treads `run` deep, each `drop` lower, toward -z, between a = 40 and b = 220; its sides from each tread down to the flight's
    underside; and a rail `rail` wide on each side outside the treads (x0..x0 + rail and x1 - rail..x1, 90 high), the whole run long. One mesh:
    positions and UVs (u = x, v = z, in cells)."""
    cols = {0: [], 3: []}
    nr = []
    tris = []

    def quad(*ps):
        u = [ps[1][k] - ps[0][k] for k in range(3)]
        w = [ps[2][k] - ps[0][k] for k in range(3)]
        n = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        length = math.sqrt(sum(c * c for c in n)) or 1.0
        first = len(nr)
        for p in ps:
            cols[0].append(tuple(float(c) for c in p))
            cols[3].append((p[0] / 100.0, p[2] / 100.0))
            nr.append(tuple(c / length for c in n))
        tris.extend([(0, (first, first + 1, first + 2), cols, nr), (0, (first, first + 2, first + 3), cols, nr)])
    under = -steps * drop - 20.0
    for i in range(steps):
        z0, z1, y = -i * run, -(i + 1) * run, -i * drop
        quad((a, y, z0), (b, y, z0), (b, y, z1), (a, y, z1))                # tread top
        quad((a, y, z1), (a, y - drop, z1), (b, y - drop, z1), (b, y, z1))  # riser down to the next tread
        for x in (a, b):                                                    # the steps' sides, down to the underside
            quad((x, under, z0), (x, y, z0), (x, y, z1), (x, under, z1))
    end = -steps * run
    for r0, r1 in ((x0, x0 + rail), (x1 - rail, x1)):                       # the rails: a box each, above the floor
        quad((r0, 90, 0), (r1, 90, 0), (r1, 90, end), (r0, 90, end))
        for x in (r0, r1):
            quad((x, 0, 0), (x, 90, 0), (x, 90, end), (x, 0, end))
    return tris


def synthetic_way_up(**kw):
    """`synthetic_way_down` mirrored in height: its treads rise from the floor toward -z, still looking up (the faces keep their order, which
    the mirror turns: their wound normals, the ones `treads_of` reads, still point up)."""
    out, memo = [], {}
    for mi, f, cols, nr in synthetic_way_down(**kw):
        if id(cols) not in memo:
            memo[id(cols)] = {0: [(p[0], -p[1], p[2]) for p in cols[0]], 3: cols[3]}
        out.append((mi, f, memo[id(cols)], nr))
    return out


def shifted(t, dx):
    """A triangle moved `dx` along x (its own columns copied)."""
    mi, f, cols, nr = t
    return (mi, f, {0: [(p[0] + dx, p[1], p[2]) for p in cols[0]], 3: cols[3]}, nr)


def extent_of(tris):
    """((x0, x1), (y0, y1), (z0, z1)) of triangles."""
    pts = [t[2][0][v] for t in tris for v in t[1]]
    return tuple((min(p[k] for p in pts), max(p[k] for p in pts)) for k in range(3))


def synthetic_frame():
    """A flat frame standing upright (Silph Co.'s kaidan_frame): 3 m wide, 3 m high, 5 cm deep; its top the one face looking up."""
    cols = {0: [], 3: []}
    nr, tris = [], []
    for ps in (((0, 0, 0), (300, 0, 0), (300, 300, 0), (0, 300, 0)), ((0, 300, 0), (300, 300, 0), (300, 300, -5), (0, 300, -5))):
        first = len(nr)
        for p in ps:
            cols[0].append(tuple(float(c) for c in p))
            cols[3].append((p[0] / 100.0, p[2] / 100.0))
            nr.append((0.0, 0.0, 1.0))
        tris.extend([(0, (first, first + 1, first + 2), cols, nr), (0, (first, first + 2, first + 3), cols, nr)])
    return tris


class StairsCutToCells(unittest.TestCase):
    """D-1023, D-1104, BUG-7f8e15da: a stairs kind of STAIRS_CUT is the room's own flight of its way on the plan's cells, never scaled: whole where
    it fits, else cut to them from its entry (the S.S. Anne 2F corridor's way down to 1F: a 2.37 x 4.31 flight on 2 x 2 cells)."""

    @classmethod
    def setUpClass(cls):
        import import_letsgo_rooms as R  # needs the importer's own packages (lz4, Pillow)
        cls.R = R

    def fake(self, flights):
        """A model holding the stairs parts `flights` ([(name, triangles)], bone i each), read as Model reads one."""
        R = self.R
        m = object.__new__(R.Model)
        m.key = "fake/corridor"
        m.m = {"bones": [{"name": n, "parent": -1} for n, _ in flights]}
        m.objects, m.extents, m.made_cache, m.children, m.surfaces = {}, {}, {}, {}, {}
        m.triangles = lambda bones, drop=(), _m=m: [t for b in bones for t in (_m.objects[b][1] if b in _m.objects else flights[b][1])]
        m.candidates = lambda words, stairs, *rest, _m=m: [(0, i, _m.extent([i])) for i in range(len(flights))]
        R.ROOM[0] = "Fake_Corridor"
        R.TIDY[0] = False   # as the pick sets it for a stairs kind
        return m

    @staticmethod
    def laid(cells, side="south", kind="stairs down"):
        return [{"kind": kind, "cells": [list(c) for c in cells], "side": side, "size": [2.0, 4.0], "group": None}]

    def levels(self, tris):
        """{tread height: its extent along z} of a piece's up-facing faces."""
        out = {}
        for p, y in self.R.treads_of(tris):
            a = out.setdefault(round(y, 3), [math.inf, -math.inf])
            a[0], a[1] = min(a[0], min(q[2] for q in p)), max(a[1], max(q[2] for q in p))
        return {y: tuple(a) for y, a in out.items()}

    def test_a_flight_that_does_not_fit_is_cut_to_its_cells_from_its_entry_unscaled_and_capped(self):
        R = self.R
        flight = synthetic_way_down()
        m = self.fake([("stairs01_test", flight)])
        cells = [(3, 2), (4, 2), (3, 3), (4, 3)]
        (mdl, obj, e, under, joins, scale, how), rec = R.cut_to_cells(m, "Fake_Corridor", "stairs down", self.laid(cells), list(R.STAIR_WORDS))
        self.assertEqual((mdl, under, joins, scale), (m, None, None, 1.0), "the room's own model, nothing under it, never scaled")
        self.assertIn("D-1104", how)
        self.assertEqual((rec["flight"], rec["way"], rec["cells"], rec["entry"]), ("stairs01_test", "down", [2, 2], 0), "its top (+z) is the side stepped on from")
        self.assertEqual(rec["flight_size"], [2.6, 2.9, 3.6], "the flight as made: 2.6 wide (its rails), 3.6 long")
        self.assertEqual(rec["window"], [[0.3, 2.3], [-2.0, 0.0]], "two cells from its top, two across about its treads' middle (1.3)")
        self.assertGreater(rec["clipped"], 0)
        self.assertGreater(rec["caps"], 0)
        cut = m.triangles([obj])
        pts = [t[2][0][v] for t in cut for v in t[1]]
        self.assertTrue(all(30 - 1e-6 <= p[0] <= 230 + 1e-6 and -200 - 1e-6 <= p[2] <= 1e-6 for p in pts), "nothing outside its cells")
        self.assertLessEqual(max(p[1] for p in pts), 1e-6, "no rail: they stand outside the cells and are dropped")
        own = set(flight[0][2][0])
        on_plane = lambda p: min(abs(p[0] - 30), abs(p[0] - 230), abs(p[2]), abs(p[2] + 200)) < 1e-6
        self.assertTrue(all(tuple(p) in own or on_plane(p) for p in pts), "no vertex moved or scaled: each is the flight's own or on a cut plane")
        whole, kept = self.levels(flight), self.levels(cut)
        self.assertEqual(sorted(kept), [-90.0, -60.0, -30.0, 0.0], "its first four treads, at their own heights")
        for y in (0.0, -30.0, -60.0):
            self.assertEqual(kept[y], whole[y], f"the tread at {y} keeps its own depth and place")
        self.assertEqual(kept[-90.0], (-200.0, -180.0), "the fourth tread, cut at the cells' edge")
        tris, e_c, q_c, _ = R.made(m, [obj], True)
        self.assertEqual(q_c, 0, "made with its top looking south, the flight's own quarter turns")
        self.assertEqual(((e_c[0][1] - e_c[0][0]) / R.UNIT, (e_c[2][1] - e_c[2][0]) / R.UNIT), (1.8, 2.0), "its treads' own width, two cells of its run")
        self.assertEqual(R.placed_way(tris, e_c, 0), "down", "stepped on from the south, it goes down")
        far = [t for t in cut if all(abs(t[2][0][v][2] + 200) < 1e-6 for v in t[1]) and t[3][t[1][0]][2] != 0.0]
        self.assertTrue(far, "the cut across the run is capped under the fourth tread")
        self.assertTrue(all(t[3][t[1][0]] == (0.0, 0.0, -1.0) for t in far), "its caps face out of the cells")
        self.assertLessEqual(len(cut), len(flight) + 2 * rec["clipped"] + 2 * rec["caps"])

    def test_a_flight_that_fits_its_cells_is_taken_whole(self):
        R = self.R
        flight = synthetic_way_down(steps=4, run=50.0, x0=30.0, x1=230.0, rail=20.0, a=50.0, b=210.0)
        m = self.fake([("stairs01_test", flight)])
        found, rec = R.cut_to_cells(m, "Fake_Corridor", "stairs down", self.laid([(3, 2), (4, 2), (3, 3), (4, 3)]), list(R.STAIR_WORDS))
        self.assertIsNone(rec)
        self.assertEqual((found[1], found[5]), (0, 1.0), "the flight itself, unscaled")
        self.assertIn("D-1023", found[6])
        self.assertEqual(m.objects, {}, "nothing cut")

    def test_a_room_with_no_single_flight_of_the_way_comes_back_with_its_parts(self):
        R = self.R
        m = self.fake([("stairs01_a", synthetic_way_down()), ("stairs01_b", synthetic_way_down(steps=5))])
        with self.assertRaises(SystemExit) as stop:
            R.cut_to_cells(m, "Fake_Corridor", "stairs down", self.laid([(3, 2), (4, 2), (3, 3), (4, 3)]), list(R.STAIR_WORDS))
        self.assertIn("2 flights that go down", str(stop.exception))
        self.assertIn("stairs01_a (a way down), stairs01_b (a way down)", str(stop.exception))
        rail = self.fake([("stairs01_rail", synthetic_way_down(steps=2))])
        with self.assertRaises(SystemExit) as stop:
            R.cut_to_cells(rail, "Fake_Corridor", "stairs down", self.laid([(3, 2), (4, 2), (3, 3), (4, 3)]), list(R.STAIR_WORDS))
        self.assertIn("0 flights that go down", str(stop.exception))
        self.assertIn("stairs01_rail (no flight: treads at 3 heights)", str(stop.exception), "three treads are no flight (a rail, a frame)")

    def test_flights_alike_are_one_flight_made_again(self):
        """Rocket Hideout B1F's model holds a flight for each of its two wells down, the same flight twice: one cut serves both."""
        R = self.R
        m = self.fake([("stairs_01_a", synthetic_way_down()), ("stairs_01_b", synthetic_way_down())])
        found, rec = R.cut_to_cells(m, "Fake_Corridor", "stairs down", self.laid([(3, 2), (4, 2), (3, 3), (4, 3)]), list(R.STAIR_WORDS))
        self.assertEqual(rec["flight"], "stairs_01_a")
        self.assertEqual(found[5], 1.0)

    def test_flights_alike_but_for_their_casings_top_are_one_flight(self):
        """Rocket Hideout B2F's model holds its two flights up as one flight twice, vertex for vertex, but for the six corners of their casing's top
        (2.94 m in one, 2.77 m in the other): the same treads, the same size on the floor, the same triangles. They are one flight, and the first is
        cut; flights whose treads differ are still two."""
        R = self.R

        def with_panel(top, drop=30.0):
            """The synthetic flight with an upright panel at its far end, `top` high: no tread (it faces along the run)."""
            tris = synthetic_way_down(drop=drop)
            cols, nr = {0: [(40.0, -200.0, -360.0), (220.0, -200.0, -360.0), (220.0, top, -360.0), (40.0, top, -360.0)], 3: [(0.0, 0.0)] * 4}, [(0.0, 0.0, -1.0)] * 4
            return tris + [(0, (0, 1, 2), cols, nr), (0, (0, 2, 3), cols, nr)]
        m = self.fake([("stairs_02#1", with_panel(150.0)), ("stairs_02#2", with_panel(133.0))])
        self.assertEqual(R.tread_levels(m.triangles([0])), R.tread_levels(m.triangles([1])))
        self.assertNotEqual(m.extent([0])[1], m.extent([1])[1], "they stand to different heights")
        found, rec = R.cut_to_cells(m, "Fake_Corridor", "stairs down", self.laid([(3, 2), (4, 2), (3, 3), (4, 3)]), list(R.STAIR_WORDS))
        self.assertEqual(rec["flight"], "stairs_02#1")
        other = self.fake([("stairs_02#1", with_panel(150.0)), ("stairs_02#3", with_panel(150.0, drop=25.0))])
        self.assertFalse(R.alike(other, [0, 1]), "treads at other heights: another flight")

    def test_a_kind_laid_on_cells_of_two_sizes_is_cut_to_the_least_of_them(self):
        """The S.S. Anne 2F corridor lays its way up on 2 x 2 cells and on 3 x 2: one piece serves both, so it is cut to what fits each unscaled."""
        R = self.R
        m = self.fake([("stairs01_test", synthetic_way_down())])
        laid = self.laid([(3, 2), (4, 2), (5, 2), (3, 3), (4, 3), (5, 3)]) + self.laid([(8, 2), (9, 2), (8, 3), (9, 3)])
        found, rec = R.cut_to_cells(m, "Fake_Corridor", "stairs down", laid, list(R.STAIR_WORDS))
        self.assertEqual(R.plan_cells(laid, "stairs down"), {(3, 2), (2, 2)})
        self.assertEqual(rec["cells"], [2, 2], "the least across (2) and along (2)")
        tris, e, q, _ = R.made(m, [found[1]], True)
        self.assertLessEqual((e[0][1] - e[0][0]) / R.UNIT, 2.0 + 1e-6)

    def test_a_set_gives_each_flight_under_it_and_a_part_holding_two_apart_is_cut_in_two(self):
        """D-1023: Silph Co.'s kaidan_set_N holds its way up and its way down (and a frame, a wall panel) and is no flight itself: each flight under
        it is the room's own flight of its way. The Pokemon Tower's stair0N_00 is one mesh with the way up at one end of the room and the well
        down at the other: each is cut out of it (`flights_apart`)."""
        R = self.R
        down = synthetic_way_down()
        up = synthetic_way_up()
        far = [shifted(t, 1500.0) for t in up]
        self.assertEqual(len(R.flights_apart(down)), 0, "one flight is not two")
        apart = R.flights_apart(down + far)
        self.assertEqual(len(apart), 2)
        ways = sorted(R.flight_way(extent_of(p)) for p in apart)
        self.assertEqual(ways, ["down", "up"])
        self.assertEqual(sorted(len(p) for p in apart), sorted([len(down), len(far)]), "each flight whole, nothing of the other")
        m = object.__new__(R.Model)
        m.key = "fake/silph"
        parts = {1: up, 2: down, 3: synthetic_frame()}
        m.m = {"bones": [{"name": "kaidan_set_1", "parent": -1}, {"name": "stairsup_1", "parent": 0}, {"name": "stairsdown_1", "parent": 0}, {"name": "kaidan_frame", "parent": 0}]}
        m.objects, m.extents, m.made_cache, m.surfaces = {}, {}, {}, {}
        m.children = {0: [1, 2, 3]}
        m.triangles = lambda bones, drop=(), _m=m: [t for b in bones for c in ([b] if b in _m.objects else _m.under(b)) for t in (_m.objects[c][1] if c in _m.objects else parts.get(c, []))]
        m.candidates = lambda words, stairs, *rest, _m=m: [(0, 0, _m.extent([0]))]
        m.surface = lambda kind: None
        R.ROOM[0] = "Fake_Silph"
        R.TIDY[0] = False
        flights, listed = R.own_flights(m, list(R.STAIR_WORDS))
        self.assertEqual([(m.name(o), w) for o, w in flights], [("stairsup_1", "up"), ("stairsdown_1", "down")])
        self.assertIn("kaidan_set_1 (a set of 2 flights", listed[0])

    def pictured(self, bones, parts, mats, named=()):
        """A model whose bones are `bones` ([(name, parent)]), the triangles of bone i `parts[i]` in material `mats[i]` (an index into the
        model's materials), and whose stairs candidates are the bones `named`, read as `own_flights` reads one."""
        R = self.R
        m = object.__new__(R.Model)
        m.key = "com_chika/fake"
        names = sorted(set(mats.values()))
        m.m = {"bones": [{"name": n, "parent": p} for n, p in bones], "materials": [{"name": n} for n in names]}
        m.objects, m.extents, m.made_cache, m.surfaces = {}, {}, {}, {}
        m.children = {}
        for i, (_, p) in enumerate(bones):
            m.children.setdefault(p, []).append(i)
        m.meshes = {i: [i] for i in parts}
        tris = {i: [(names.index(mats[i]),) + tuple(t[1:]) for t in ts] for i, ts in parts.items()}
        m.triangles = lambda bs, drop=(), _m=m: [t for b in bs for c in ([b] if b in _m.objects else _m.under(b)) for t in (_m.objects[c][1] if c in _m.objects else tris.get(c, []))]
        m.candidates = lambda words, stairs, *rest, _m=m: [(0, i, _m.extent([i])) for i in named]
        m.surface = lambda kind: None
        R.ROOM[0] = "Fake_Tunnel"
        R.TIDY[0] = False
        return m

    def test_a_stairs_part_named_only_by_its_picture_is_the_rooms_own(self):
        """BUG-491ee0d8: the Underground Path tunnels' two flights up (one at each end) are one part whose name is a hash, under the model's root,
        in the picture stair01_com_chika. The candidate search reads no hashed name, so the rule found no flight of the room's own and left the
        four ways up as floor. A hashed part whose picture names stairs is a stairs part of the room; one that a stairs part already counted
        holds is not read twice, and a hashed part in another picture (the tunnel's lamps) is none."""
        R = self.R
        up = synthetic_way_up()
        far = [shifted(t, 1500.0) for t in up]
        bones = [("underground01_00_model", -1), ("c0e36940647dbf5f0665b9119b", 0), ("e9ee7320100f2dc4c625a2f75", 0)]
        m = self.pictured(bones, {1: up + far, 2: synthetic_frame()}, {1: "stair01_com_chika", 2: "light01_com_chika"})
        self.assertEqual(R.pictured_stairs(m, list(R.STAIR_WORDS), set()), [1], "the stairs picture's part, not the lamp's")
        flights, listed = R.own_flights(m, list(R.STAIR_WORDS))
        self.assertEqual([(m.name(o), w) for o, w in flights], [("c0e36940647dbf5f0665b9119b#flight0", "up"), ("c0e36940647dbf5f0665b9119b#flight1", "up")])
        self.assertTrue(R.alike(m, [o for o, _ in flights]), "the two ends' flights are one flight made twice")
        found, rec = R.cut_to_cells(m, "Fake_Tunnel", "stairs up", self.laid([(1, 3), (2, 3), (1, 4), (2, 4)], kind="stairs up"), list(R.STAIR_WORDS))
        self.assertEqual(rec and rec["flight"] or m.name(found[1]), "c0e36940647dbf5f0665b9119b#flight0", "the room's own flight, not floor")
        # A hashed flight under a stairs part the search names (the Pokemon Tower's stair0N_00) is that part's: read once, not twice.
        bones = [("t005r0302_room", -1), ("stair02_00", 0), ("b65f9e8b033ad45304de5cc6ff", 1)]
        m = self.pictured(bones, {2: up + far}, {2: "stair01_t005r03"}, named=(1,))
        self.assertEqual(R.pictured_stairs(m, list(R.STAIR_WORDS), set(m.under(1))), [])
        flights, _ = R.own_flights(m, list(R.STAIR_WORDS))
        self.assertEqual([m.name(o) for o, _ in flights], ["stair02_00#flight0", "stair02_00#flight1"])
        # A hashed flight under a named part that is no stairs part (the Celadon Condominiums' under t007r0102_step01) is that part's: not read.
        bones = [("t007r0102_room", -1), ("t007r0102_step01", 0), ("bf3429e8e04b7d8549b7c", 1)]
        m = self.pictured(bones, {2: up + far}, {2: "stairs01_t007r01"})
        self.assertEqual(R.pictured_stairs(m, list(R.STAIR_WORDS), set()), [])
        self.assertEqual(R.own_flights(m, list(R.STAIR_WORDS))[0], [])

    def test_the_ss_anne_2f_corridor_cuts_its_way_down_on_its_own_cells(self):
        R = self.R
        self.assertIn("stairs down", R.STAIRS_CUT["SSAnne_2F_Corridor"])
        laid = load("room-plans.json")["rooms"]["SSAnne_2F_Corridor"]
        down = [p for p in laid if p["kind"] == "stairs down"]
        # FireRed (data/maps/SSAnne_2F_Corridor/map.json): warp 0 at (2, 2), MB_DOWN_RIGHT_STAIR_WARP, to the 1F corridor; its flight is east of it
        self.assertEqual([(p["cells"], p["side"], p["size"]) for p in down], [([[3, 2], [4, 2], [3, 3], [4, 3]], "west", [2.0, 4.0])])
        self.assertEqual(R.plan_cells(laid, "stairs down"), {(2, 2)}, "its own 2 x 2 cells; the plan's size also counts the step cells beside it (RC-31)")

    def test_the_corridors_own_flight_down_is_cut_to_its_2x2_cells(self):
        R = self.R
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "t006r0303")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        name = "SSAnne_2F_Corridor"
        row = {r["map"]: r for r in load("rooms.json")["rooms"]}[name]
        m = R.Model(romfs, row["letsgo"])
        R.ROOM[0] = name
        found, rec = R.cut_to_cells(m, name, "stairs down", load("room-plans.json")["rooms"][name], list(R.STAIR_WORDS))
        self.assertEqual((rec["flight"], rec["way"], rec["flight_size"], rec["entry"]), ("stairs01_t006r0303#1", "down", [2.369, 3.225, 4.31], 3))
        self.assertEqual(rec["window"], [[3.0, 5.0], [2.283, 4.283]], "from its top tread at x 3.0, about its treads (z 2.288 to 4.278)")
        tris, e, q, _ = R.made(m, [found[1]], True)
        self.assertEqual(q, 3)
        size = [round((e[k][1] - e[k][0]) / R.UNIT, 3) for k in range(3)]
        self.assertEqual((size[0], size[2]), (2.0, 2.0), f"its 2 x 2 cells: {size}")
        whole = {round(y / R.UNIT, 2) for _, y in R.treads_of(m.triangles([m.objects[found[1]][0]])) if y <= 0}
        kept = {round(y / R.UNIT, 2) for _, y in R.treads_of(tris) if y <= 0}
        self.assertEqual(sorted(kept), [-1.05, -0.9, -0.75, -0.6, -0.45, -0.3, -0.15, -0.0], "its first eight treads, 0.15 a step as the model's")
        self.assertLessEqual(kept, whole)

    def test_the_last_import_cuts_only_the_listed_stairs(self):
        rooms = last_import()
        if "SSAnne_2F_Corridor" not in rooms:
            self.skipTest("the last room import has no S.S. Anne 2F corridor")
        item = rooms["SSAnne_2F_Corridor"]["pieces"]["stairs down"]
        self.assertEqual(item["cut"]["flight"], "stairs01_t006r0303#1")
        self.assertTrue(item["size"][0] <= 2.0 + 1e-6 and item["size"][2] <= 2.0 + 1e-6, item["size"])
        self.assertEqual((item["counted"], item["worst"], item["side"]), ([1.0, 1.0], 1.0, "west"), "drawn on its cells unscaled")
        self.assertNotIn("unbound", item)
        for name, room in rooms.items():
            for kind, piece in room["pieces"].items():
                if "cut" in piece:
                    self.assertIn(kind, self.R.STAIRS_CUT.get(name, ()), f"{name} {kind}: only the listed stairs are cut")

    @staticmethod
    def named_by_way():
        """{(room, kind)}: every stairs piece the plan names by its way (D-965) on cells the kind table calls plain stairs (rooms.json's
        corrections included): the pieces the game draws since #1094, which it drew squeezed on their own cells."""
        import game_data
        world = {m["source"]: m for m in json.load(open(game_data.data_file("world.json", PROTO), encoding="utf-8"))["maps"]}
        table = load("room-kinds.json")
        by = {(r["tileset"], int(i, 16)): r["kind"] for r in table["rows"] for i in r["ids"]}
        fixed = {(c["map"], tuple(c["at"])): c["kind"] for c in load("rooms.json")["corrections"] if c.get("kind")}
        out = set()
        for room, laid in load("room-plans.json")["rooms"].items():
            m = world[room]
            w = len(m["tiles"][0])

            def table_kind(x, z):
                mid = m["cells"][z * w + x] & 0x3FF
                return fixed.get((room, (x, z)), by.get((m["tilesets"][1 if mid >= 0x280 else 0], mid)))
            out |= {(room, p["kind"]) for p in laid if p["kind"] in ("stairs up", "stairs down") and all(table_kind(*c) == "stairs" for c in p["cells"])}
        return out

    # #1096 (BUG-9267638e): the Celadon Condominiums' stairs, whose plans no longer count a lane beside the arrival, are drawn on their own
    # cells by the same rule (their room's model has no stairs part: the ways down borrow a flight that fits whole, the ways up are floor).
    ARRIVAL_WAY_OFF = {(f"CeladonCity_Condominiums_{floor}", kind) for floor in ("2F", "3F") for kind in ("stairs up", "stairs down")}
    # D-1023: Silph Co.'s odd floors, whose kinds the table already names by their way: their own kaidan_set flights, as on the even floors.
    SILPH_ODD = {("SilphCo_1F", "stairs up"), ("SilphCo_11F", "stairs down")} | {(f"SilphCo_{f}F", k) for f in (3, 5, 7, 9) for k in ("stairs up", "stairs down")}
    # The importer suite (#1109): the ways up the 0.17.2 way-up test failed on the line, whose kinds the table already names "stairs up": the
    # Celadon Hotel's (no stairs part; the line's pick a 1.2 m flight), Rocket Hideout B2F's two (the S.S. Anne's flight, squeezed to 0.46 on
    # their cells; the room's own flights up are one flight twice) and Copycat's House 1F's (its own flight, left out on the line at 0.34).
    WAYS_UP_NOT_WHOLE = {("CeladonCity_Hotel", "stairs up"), ("RocketHideout_B2F", "stairs up"), ("SaffronCity_CopycatsHouse_1F", "stairs up")}
    # Of them, the one the rule leaves floor because the line's own pick is no way up (0.17.2), not because it is drawn below half.
    NO_WAY_UP = {("CeladonCity_Hotel", "stairs up")}

    def test_every_stairs_piece_named_by_its_way_on_plain_stairs_cells_is_drawn_on_its_own_cells(self):
        """D-1023, D-1104: the 40 pieces of 23 rooms (Pokemon Tower, Rocket Hideout, the S.S. Anne, Silph Co.'s even floors, the Underground Path)
        are each on STAIRS_CUT, and so are the Celadon Condominiums' (#1096), Silph Co.'s odd floors' and the three rooms whose ways up the way-up
        test failed on the line (WAYS_UP_NOT_WHOLE); nothing else is. Each listed kind's every piece is one of them."""
        R = self.R
        listed = {(room, kind) for room, kinds in R.STAIRS_CUT.items() for kind in kinds}
        found = self.named_by_way()
        self.assertEqual(len(found), 36, "36 kinds: 40 pieces")
        self.assertEqual(len({room for room, _ in found}), 23)
        want = found | self.ARRIVAL_WAY_OFF | self.SILPH_ODD | self.WAYS_UP_NOT_WHOLE
        self.assertEqual(listed, want, f"listed, not wanted: {sorted(listed - want)}; wanted, not listed: {sorted(want - listed)}")

    def test_each_listed_rooms_own_flights_are_read_from_its_parts(self):
        """The room's own flights as `own_flights` reads them from Let's Go's models (needs FIRERED_LETSGO_ROMFS): a set (Silph Co.), flights
        apart in one mesh (the Pokemon Tower; the S.S. Anne 1F corridor's, which RC-16 alone would leave out as its wall), flights alike (Rocket
        Hideout B1F's two wells), flights apart in a part Let's Go names only by its picture (BUG-491ee0d8: the Underground Path's tunnels, one
        flight up at each end), and none (the Celadon Condominiums, whose hashed flights hang from their part t007r010N_step01, a name that is
        no stairs word; the Celadon Hotel)."""
        R = self.R
        romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
        if not os.path.isdir(os.path.join(romfs, "bin", "field", "model", "t011r04")):
            self.skipTest("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        rows = {r["map"]: r for r in load("rooms.json")["rooms"]}
        want = {
            "SilphCo_2F": [("stairsup_1", "up"), ("stairsdown_1", "down")],
            "SilphCo_6F": [("stairsup_6", "up"), ("stairsdown_6", "down")],
            "PokemonTower_2F": [("stair02_00#flight0", "up"), ("stair02_00#flight1", "down")],
            "PokemonTower_6F": [("stair06_00#flight0", "up"), ("stair06_00#flight1", "down")],
            "SSAnne_1F_Corridor": [("stairs01_t006r0302#flight0", "up"), ("stairs01_t006r0302#flight1", "down")],
            "RocketHideout_B1F": [("stairs_01#0", "up"), ("stairs_01#1", "down"), ("stairs_01#2", "down")],
            "RocketHideout_B3F": [("stairs_03_01", "up"), ("stairs_03_02", "down")],
            "RocketHideout_B2F": [("stairs_02#0", "down"), ("stairs_02#1", "up"), ("stairs_02#2", "up")],
            "SaffronCity_CopycatsHouse_1F": [("stairs_t011r0101", "up")],
            "UndergroundPath_NorthSouthTunnel": [("a867290ef434d56244889410#flight0", "up"), ("a867290ef434d56244889410#flight1", "up")],
            "UndergroundPath_EastWestTunnel": [("c0e36940647dbf5f0665b9119b#flight0", "up"), ("c0e36940647dbf5f0665b9119b#flight1", "up")],
            "CeladonCity_Condominiums_2F": [],
            "CeladonCity_Hotel": [],
        }
        for name, flights in want.items():
            R.ROOM[0] = name
            R.TIDY[0] = False
            m = R.Model(romfs, rows[name]["letsgo"])
            got, parts = R.own_flights(m, list(R.STAIR_WORDS))
            self.assertEqual([(m.name(o), w) for o, w in got], flights, f"{name}: {parts}")
        m = R.Model(romfs, rows["RocketHideout_B1F"]["letsgo"])
        R.ROOM[0] = "RocketHideout_B1F"
        downs = [o for o, w in R.own_flights(m, list(R.STAIR_WORDS))[0] if w == "down"]
        self.assertTrue(R.alike(m, downs), "the two wells' flights are one flight made twice")
        m = R.Model(romfs, rows["RocketHideout_B2F"]["letsgo"])
        R.ROOM[0] = "RocketHideout_B2F"
        ups = [o for o, w in R.own_flights(m, list(R.STAIR_WORDS))[0] if w == "up"]
        self.assertEqual([round((m.extent([o])[1][1]) / R.UNIT, 2) for o in ups], [2.94, 2.77], "their casing's tops")
        self.assertTrue(R.alike(m, ups), "B2F's two flights up are one flight made twice, but for their casing's top")

    def test_the_last_import_draws_each_listed_stairs_on_its_own_cells_unscaled_or_leaves_it_floor(self):
        """D-1023: in the last import, each listed kind's piece fits the plan's own cells of each of its pieces unscaled (the game lays a stairs
        piece on its cells' box, squeezed to it, never stretched: presentation.rs squeeze_scale). Where the rule found no flight, the piece is never
        worse than the line's (#1104): the line's own pick, kept (`line_kept`) because the game draws it at half or more on its cells (RC-19) and,
        for a way up, it is one (the 0.17.2 test the line's pick passes: it reaches the height it leads to); or no piece, listed as left out with
        the room's stairs parts (its cells keep the room's floor), because the line's is drawn below half or, for a way up, is no way up (the
        Celadon Hotel's: the line's fallback, a house's 1.2 m flight; the hotel's staircase leads nowhere in FireRed, rooms.rs's stairs census)."""
        R = self.R
        rooms = last_import()
        if not any(name in rooms for name in R.STAIRS_CUT):
            self.skipTest("the last room import has none of the listed rooms")
        plans = load("room-plans.json")["rooms"]
        left, kept = set(), set()
        for name, kinds in R.STAIRS_CUT.items():
            if name not in rooms:
                continue
            for kind in kinds:
                art = rooms[name]["pieces"].get(kind)
                if art is None:
                    out = rooms[name].get("left_out", {}).get(kind)
                    self.assertIsNotNone(out, f"{name} {kind}: neither a piece nor left out")
                    self.assertIn("D-1023", out["why"])
                    if (name, kind) in self.NO_WAY_UP:
                        self.assertIn("but it is no way up", out["why"], f"{name} {kind}: left out because the line's own pick is no way up")
                        self.assertIn("(0.17.2)", out["why"])
                    else:
                        self.assertIn("below half (RC-19)", out["why"], f"{name} {kind}: left out only where the line's own pick is drawn below half")
                    left.add((name, kind))
                    continue
                if "line_kept" in art:
                    self.assertIn("D-1023", art["line_kept"]["why"])
                    self.assertGreaterEqual(min(art["line_kept"]["drawn"]), 0.5, f"{name} {kind}: the line's pick kept below half")
                    if kind == "stairs up":
                        self.assertGreaterEqual(art["size"][1], 0.9 * 2.8, f"{name} {kind}: a way up kept that does not reach the height it leads to")
                    for across, along in R.plan_cells(plans[name], kind):
                        self.assertGreaterEqual(min(across / art["size"][0], along / art["size"][2]), 0.5 - 1e-3, f"{name} {kind}: {art['size']} on {across} x {along} cells")
                    kept.add((name, kind))
                    continue
                for across, along in R.plan_cells(plans[name], kind):
                    self.assertLessEqual(art["size"][0], across + 1e-3, f"{name} {kind}: {art['size']} on {across} x {along} cells")
                    self.assertLessEqual(art["size"][2], along + 1e-3, f"{name} {kind}: {art['size']} on {across} x {along} cells")
        if "UndergroundPath_NorthSouthTunnel" in rooms and "CeladonCity_Condominiums_3F" in rooms:
            self.assertEqual(left - self.NO_WAY_UP, set(), "BUG-491ee0d8: the tunnels' ways up are their own flights, read from the part Let's Go names "
                             "only by its picture, cut to their 3 x 2 cells: no way up but the hotel's is floor")
            for tunnel in ("UndergroundPath_EastWestTunnel", "UndergroundPath_NorthSouthTunnel"):
                self.assertIn("flight", rooms[tunnel]["pieces"]["stairs up"]["cut"]["flight"], f"{tunnel}: its own flight, cut to its cells")
        if "CeladonCity_Hotel" in rooms:
            # (12-21, changed: the owner, "Dropping off unacceptable": the hotel's way up, left floor until now, is a flight made by rule on its cells)
            self.assertEqual(left & self.NO_WAY_UP, set())
            self.assertEqual(rooms["CeladonCity_Hotel"]["pieces"]["stairs up"]["source"], "made:stairs_up")
            self.assertEqual(kept, {("CeladonCity_Condominiums_2F", "stairs up"), ("CeladonCity_Condominiums_3F", "stairs up")},
                             "the condominiums' model has no stairs part and no other room's flight up fits 2 x 2 cells whole: the line's is kept")


class FloorAndRuns(unittest.TestCase):
    """furn-never-left-out (B): the lump floor asked for a part far larger than its cell, and whole pieces laid along a run longer than the piece."""

    @classmethod
    def setUpClass(cls):
        import import_letsgo_rooms
        cls.R = import_letsgo_rooms

    def test_a_part_under_a_quarter_of_its_cell_whole_asks_the_lower_floor(self):
        R = self.R
        big = ([0, 1500], [0, 40], [0, 1500])      # 15 x 15 cells on a 1 x 1 cell: 0.067
        near = ([0, 150], [0, 40], [0, 150])       # 1.5 x 1.5: 0.67
        self.assertEqual(R.lump_floor(big, (1, 1)), R.LOW_LUMPS)
        self.assertIsNone(R.lump_floor(near, (1, 1)), "a part that nearly fits keeps the heap rule's floor")

    def test_a_one_cell_piece_is_laid_whole_along_a_four_cell_run_of_a_kind_that_does_not_repeat(self):
        R = self.R
        piece = ([0, 100], [0, 70], [0, 100])      # 1 x 1 cell
        self.assertFalse(R.squeeze_every(piece, 0, (4, 1), [(1, 1)])[2], "one piece for every run does not fit the 4 x 1 run")
        sx, sz, fits, along = R.lay_along(piece, 0, (4, 1), [(1, 1)])
        self.assertEqual((fits, along, sx, sz), (True, True, 1.0, 1.0), "four whole pieces at true size")
        # a piece that fits every run as it is stays one piece
        self.assertEqual(R.lay_along(piece, 0, (1, 1), [(1, 1)])[2:], (True, False))
        # a piece that fits neither way is neither
        huge = ([0, 900], [0, 70], [0, 900])
        self.assertEqual(R.lay_along(huge, 0, (4, 1), [(1, 1)])[2:], (False, False))


class FewLumpsAreGroupsToo(unittest.TestCase):
    """furn-never-left-out (B): a part of fewer than MANY_LUMPS lumps offers no lump group, so a kind whose nearest whole piece is under a quarter of its cell (the S.S. Anne
    Kitchen's food at 0.078) was left with that piece scaled; asked with a lower floor (`many`), the same part offers a lump or two of its own."""

    def _part(self, n):
        import import_letsgo_rooms as R

        def quad(x0, x1, z0, z1, y):
            cols = {0: [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]}
            nr = [(0.0, 1.0, 0.0)] * 4
            return [(0, (0, 1, 2), cols, nr), (0, (0, 2, 3), cols, nr)]
        lumps = [((1000 * k, 1000 * k + 100, 0, 100), quad(1000 * k, 1000 * k + 100, 0, 100, 40)) for k in range(n)]
        m = object.__new__(R.Model)
        m.m = {"bones": [{"name": "food", "parent": -1}]}
        m.objects, m.splits, m.grouped, m.group_of, m.near_cache, m.lump_cache = {}, {}, {}, {}, {}, {}
        m.lumps = lambda bone, _l=lumps: _l
        m.lump_stack = lambda bone, _n=len(lumps): [[] for _ in range(_n)]
        m.set_components = lambda bone: ({}, {})
        m.lump_tops = lambda bone, _n=len(lumps): [40.0] * _n
        m.figure_copies = lambda bone: []
        return m

    def test_a_part_of_ten_lumps_gives_no_group_until_the_floor_is_lowered(self):
        m = self._part(10)
        self.assertEqual(m.lump_groups(0, (1, 1)), [], "ten lumps are under MANY_LUMPS: the heap rule is not asked")
        self.assertTrue(m.lump_groups(0, (1, 1), many=2), "asked with a floor of two, a lump of the part is a piece for the cell")


class KitchenNeedsBody(unittest.TestCase):
    """kitchen-needs-body: a kitchen piece without a body is no kitchen. Made-up part: two door-front lumps (and, in one case, a counter lump small enough to
    join them) among 48 far-off specks (a heap: MANY_LUMPS). The counter run of Mr. Psychic's house is one lump too big for a cell's window, so its group of
    doors alone had no counter top (two flat black panels)."""

    @classmethod
    def setUpClass(cls):
        import import_letsgo_rooms
        cls.R = import_letsgo_rooms

    def _part(self, counter_width):
        def quad(x0, x1, z0, z1, y):
            cols = {0: [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]}
            nr = [(0.0, 1.0, 0.0)] * 4
            return [(0, (0, 1, 2), cols, nr), (0, (0, 2, 3), cols, nr)]
        def door(x0, x1, z):
            cols = {0: [(x0, 0.0, z), (x1, 0.0, z), (x1, 30.0, z), (x0, 30.0, z)]}
            nr = [(0.0, 0.0, 1.0)] * 4
            return [(0, (0, 1, 2), cols, nr), (0, (0, 2, 3), cols, nr)]
        lumps = [((0, counter_width, 0, 100), quad(0, counter_width, 0, 100, 70)),
                 ((10, 60, 40, 100), door(10, 60, 100)),
                 ((65, 115, 40, 100), door(65, 115, 100))]
        lumps += [((1000 + 10 * k, 1001 + 10 * k, 500, 501), quad(1000 + 10 * k, 1001 + 10 * k, 500, 501, 1)) for k in range(48)]
        m = object.__new__(self.R.Model)
        m.m = {"bones": [{"name": "bm_kitchen02", "parent": -1}]}
        m.objects, m.splits, m.grouped, m.group_of, m.near_cache, m.lump_cache = {}, {}, {}, {}, {}, {}
        m.lumps = lambda bone, _l=lumps: _l
        m.lump_stack = lambda bone, _n=len(lumps): [[] for _ in range(_n)]
        m.set_components = lambda bone: ({}, {})
        m.lump_tops = lambda bone, _n=len(lumps): [50.0] * _n
        m.figure_copies = lambda bone: []
        return m

    def test_a_group_of_doors_alone_is_no_kitchen(self):
        m = self._part(300)        # the counter run is too big for the window: the groups are doors
        groups = [g for g in m.lump_groups(0, (1, 1)) if len(m.objects[g][1]) == 4]
        self.assertTrue(groups, "the made-up part offers a group of the two doors")
        self.assertEqual(self.R.bodied_groups(m, groups, "kitchen", False), [], "doors with no top are no kitchen")

    def test_other_kinds_and_shipped_rooms_keep_their_groups(self):
        m = self._part(300)
        groups = [g for g in m.lump_groups(0, (1, 1)) if len(m.objects[g][1]) == 4]
        self.assertEqual(self.R.bodied_groups(m, groups, "shelf", False), groups)
        self.assertEqual(self.R.bodied_groups(m, groups, "kitchen", True), groups, "a room the newest release shipped keeps its pieces")

    def test_a_group_with_a_counter_top_is_kept(self):
        m = self._part(100)        # the counter lump fits the window and joins the doors
        groups = [g for g in m.lump_groups(0, (1, 1)) if len(m.objects[g][1]) > 4]
        self.assertTrue(groups, "a group with the counter lump")
        self.assertEqual(self.R.bodied_groups(m, groups, "kitchen", False), groups)

    def test_a_whole_figure_a_part_is_made_of_twice_is_asked_by_its_own_outline(self):
        """12-21: a kitchen part that is two identical units side by side gives them as whole figures (`figure_copies`), objects no lump group was recorded for: the question for their body
        ended the import of every room after it."""
        m = self._part(300)
        unit, doors = m.lumps(0)[0][1], m.lumps(0)[1][1]
        m.extents = {}
        m.triangles = lambda ids: [t for i in ids for t in m.objects[i][1]]
        m.objects[900], m.objects[901] = (0, unit, "outline0"), (0, doors, "outline1")
        self.assertEqual(self.R.bodied_groups(m, [900, 901], "kitchen", False), [900], "the unit has its top, the doors have none")


if __name__ == "__main__":
    unittest.main()
