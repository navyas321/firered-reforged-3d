import os
import tempfile
import unittest
import scene_fit as S


class Fit(unittest.TestCase):
    def test_a_turned_and_slid_floor_is_found(self):
        walk = {(x, z) for x in range(0, 12) for z in range(0, 5)} | {(x, z) for x in range(2, 5) for z in range(5, 9)}
        for turn in S.TURNS:
            # A floor that is `walk` turned back by `turn` and slid, with a margin of ground round it.
            base = {(x - 40, z + 17) for x, z in walk} | {(x - 40, z + 17) for x in range(-2, 14) for z in range(-1, 6)}
            floor = S.turned(base, (360 - turn) % 360)
            t, at, covered, total = S.fit(floor, walk)
            self.assertEqual((covered, total), (len(walk), len(walk)), turn)
            self.assertTrue(all((x - at[0], z - at[1]) in S.turned(floor, t) for x, z in walk))


def made_scene(cells, hull_cells=()):
    """A made scene (glb): a floor part of one picture over `cells` at y 0 (a quad inside each cell, picture coordinates 1 a cell) and a part named body_white
    one cell below over `hull_cells`; under a root node the way the importer's scenes are."""
    import os
    import tempfile
    import gf2glb
    g = gf2glb.GLB()
    g.j["materials"].append(dict(name="floor"))
    g.j["nodes"] += [dict(name="letsgo_root", children=[1, 2]), dict(name="floor", mesh=0), dict(name="body_white", mesh=1)]
    for name, cs, y in (("floor", cells, 0.0), ("body_white", hull_cells, -100.0)):
        pos, uv, idx = [], [], []
        for x, z in sorted(cs):
            b = len(pos)
            for dx, dz in ((-.4, -.4), (-.4, .4), (.4, .4), (.4, -.4)):
                pos.append(((x + dx) * 100.0, y, (z + dz) * 100.0))
                uv.append((x + dx, z + dz))
            idx += [b, b + 1, b + 2, b, b + 2, b + 3]
        g.j["meshes"].append(dict(name=name, primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True), TEXCOORD_0=g.acc(uv, "VEC2")),
                                                               indices=g.acc(idx, "SCALAR", 5125, 34963), material=0)]))
    g.j["scenes"][0]["nodes"] = [0]
    for k in ("textures", "images"):
        if not g.j[k]:
            del g.j[k]
    path = os.path.join(tempfile.mkdtemp(), "scene.glb")
    g.save(path)
    return path


class DeckGround(unittest.TestCase):

    def test_a_part_lower_than_the_clearance_is_listed_with_its_height_over_the_floor_and_the_ground_itself_is_not(self):
        import os
        import tempfile
        import gf2glb
        g = gf2glb.GLB()
        g.j["materials"].append(dict(name="m"))
        g.j["nodes"] += [dict(name="letsgo_root", children=[1, 2, 3, 4]), dict(name="floor", mesh=0), dict(name="beam", mesh=1), dict(name="hull", mesh=2), dict(name="tall", mesh=3)]
        def quad(y0, y1, x):
            # a wall one cell wide at cell x from y0 to y1 (raw), made of two triangles
            pos = [(x * 100.0 - 20, y0, 0.0), (x * 100.0 + 20, y0, 0.0), (x * 100.0 + 20, y1, 0.0), (x * 100.0 - 20, y1, 0.0)]
            return pos, [0, 1, 2, 0, 2, 3]
        for name, (pos, idx) in (("floor", ([(-50.0, 0.0, -50.0), (-50.0, 0.0, 450.0), (450.0, 0.0, 450.0), (450.0, 0.0, -50.0)], [0, 1, 2, 0, 2, 3])),
                                 ("beam", quad(120.0, 160.0, 1)), ("hull", quad(-300.0, -10.0, 3)), ("tall", quad(100.0, 500.0, 4))):
            g.j["meshes"].append(dict(name=name, primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)), indices=g.acc(idx, "SCALAR", 5125, 34963))]))
        g.j["scenes"][0]["nodes"] = [0]
        for k in ("textures", "images"):
            if not g.j[k]:
                del g.j[k]
        path = os.path.join(tempfile.mkdtemp(), "s.glb")
        g.save(path)
        walk = {(x, 0) for x in range(5)}
        low = S.under_clearance(path, walk, 0, (0, 0), 0.0, 0.25, 2.0)
        self.assertEqual(sorted(low), ["beam", "tall"], "the beam hangs over cell 1 between 1.2 and 1.6 cells and a wall rises through the window over cell 4 (middle above it): listed; the hull is under the floor and the floor is the ground: neither")
        self.assertEqual(low["beam"], ([(1, 0)], 1.2, 1.6))
        self.assertEqual(low["tall"], ([(4, 0)], 1.0, 5.0))

    def test_the_last_imports_deck_has_planks_under_every_walkable_cell(self):
        """The deck's census over the last room import (ROOMS_MANIFEST, else this clone's assets): no walkable cell without planks. Skipped without a room import."""
        import json
        import os
        proto = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
        manifest = next((p for p in (os.environ.get("ROOMS_MANIFEST"), os.path.join(proto, "assets", "letsgo", "rooms", "rooms.json")) if p and os.path.exists(p)), None)
        if manifest is None:
            self.skipTest("no room import here")
        deck = json.load(open(manifest, encoding="utf-8"))["rooms"].get("SSAnne_Deck")
        if not deck or "scene" not in deck:
            self.skipTest("the import has no S.S. Anne deck scene")
        self.assertEqual(deck["scene"]["without_ground"], 0)

    def test_a_scene_with_no_ground_under_the_walkable_cells_stops(self):
        path = made_scene({(50, 50)})
        with self.assertRaisesRegex(SystemExit, "no part of the scene's ground covers a walkable cell: no part to take the ground from"):
            S.fill_parts(S.ground_parts(path), {(0, 0)}, set(), 0, (0, 0))


if __name__ == "__main__":
    unittest.main()


def flat(x0, x1, z0, z1, y=0.0):
    return [(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)]


def write(path, things):
    """A made scene: [(material, quads)]."""
    import gf2glb
    g = gf2glb.GLB()
    for mat, quads in things:
        mi = g.material(mat, None, False, False, color=(0.5, 0.5, 0.5, 1.0), extras=dict(kind=1, shader='x', tex=[], cloud=-1))
        pos, idx = [], []
        for quad in quads:
            base = len(pos)
            pos += quad
            idx += [base, base + 1, base + 2, base, base + 2, base + 3]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='n%d' % len(g.j['nodes']), mesh=len(g.j['meshes']) - 1))
        g.j['scenes'][0]['nodes'].append(len(g.j['nodes']) - 1)
    g.save(path)


class DeckGroundHalfCells(unittest.TestCase):
    """The sailor beside the S.S. Anne's deck walked on air: a cell the hull's edge merely touches counted as having ground, so no planks were laid under it."""

    def test_a_cell_the_planks_only_touch_has_no_ground_and_gets_its_quad(self):
        path = os.path.join(tempfile.mkdtemp(), "deck.glb")
        write(path, [("floor", [[(x, y, z) for x, y, z in flat(-50.0, 55.0, -50.0, 50.0)][::-1]])])
        self.assertIn((1, 0), S.ground_cells(path)[0], "touched: the old measure counts it")
        self.assertEqual(S.well_covered(path, {(0, 0), (1, 0), (2, 0)}), {(0, 0)})
