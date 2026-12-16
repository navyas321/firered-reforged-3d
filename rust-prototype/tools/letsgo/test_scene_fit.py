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
    """Deck rule 1: a walkable cell the scene's ground does not cover gets a quad of the part that covers most of the walkable cells."""

    def test_an_uncovered_walkable_cell_gets_a_quad_of_the_most_covering_part(self):
        import scene_ground as G
        path = made_scene({(0, 0), (1, 0), (2, 0)}, hull_cells={(3, 0)})
        walk = {(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)}
        ground, _ = S.ground_cells(path)
        self.assertEqual(ground, {(0, 0), (1, 0), (2, 0)})
        parts = S.ground_parts(path)
        runs = S.fill_parts(parts, walk, walk & ground, 0, (0, 0))
        self.assertEqual(runs, [([(3, 0), (4, 0)], (0, 0))], "the floor part (mesh 0) takes both cells")
        listing = G.fill(path, parts, runs, 0, (0, 0))
        self.assertEqual([(c, p) for c, p, _ in listing], [((3, 0), "floor"), ((4, 0), "floor")])
        self.assertEqual(listing[0][2], ["body_white"], "what the scene holds under the cell is named: the hull")
        self.assertEqual(listing[1][2], [], "nothing under a cell over open sea is listed as nothing")
        after, _ = S.ground_cells(path)
        self.assertEqual(walk - after, set(), "every walkable cell has ground now")
        j, blob = S._glb(path)
        quad = j["meshes"][-1]["primitives"][0]
        uv = S._accessor(j, blob, quad["attributes"]["TEXCOORD_0"])
        pos = S._accessor(j, blob, quad["attributes"]["POSITION"])
        for p, t in zip(pos, uv):
            self.assertAlmostEqual(t[0], p[0] / 100.0, 4, "the picture runs on across the new cell as on the part's own cells")
            self.assertAlmostEqual(t[1], p[2] / 100.0, 4)

    def test_a_turned_and_slid_scene_gets_its_quads_on_the_maps_cells(self):
        import scene_ground as G
        path = made_scene({(0, 0), (1, 0), (2, 0)})
        walk = {(10 + x, 5 + z) for x in range(4) for z in range(1)}   # the scene slid (10, 5): map cells x 10..13, the scene covers 10..12
        runs = S.fill_parts(S.ground_parts(path), walk, {(10, 5), (11, 5), (12, 5)}, 0, (10, 5))
        G.fill(path, S.ground_parts(path), runs, 0, (10, 5))
        after, _ = S.ground_cells(path)
        self.assertEqual(walk - {(x + 10, z + 5) for x, z in after}, set(), "no walkable cell is left without ground")
        turned = made_scene({(0, 0), (1, 0), (2, 0)})
        walk90 = {(10, 5 + k) for k in range(4)}      # turned 90: the scene's x runs along the map's -z
        t, at, covered, total = S.fit(S.ground_cells(turned)[0], walk90)
        self.assertEqual(covered, 3)
        runs = S.fill_parts(S.ground_parts(turned), walk90, {c for c in walk90 if (c[0] - at[0], c[1] - at[1]) in S.turned(S.ground_cells(turned)[0], t)}, t, at)
        G.fill(turned, S.ground_parts(turned), runs, t, at)
        after = {(x + at[0], z + at[1]) for x, z in S.turned(S.ground_cells(turned)[0], t)}
        self.assertEqual(walk90 - after, set())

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

    def test_the_walk_band_over_walkable_cells_is_cut_out_of_the_scene(self):
        """BUG-53dbaa31: today deck rule 4 only lists what stands lower than the clearance over a walkable cell (a wall the player walks through);
        now those triangles are cut, what is under the floor, the floor itself, what hangs above the clearance and what stands over other cells stay."""
        import os
        import tempfile
        import gf2glb
        import scene_ground
        g = gf2glb.GLB()
        g.j["materials"].append(dict(name="m"))
        g.j["nodes"] += [dict(name="letsgo_root", children=[1, 2, 3, 4, 5]), dict(name="floor", mesh=0), dict(name="beam", mesh=1), dict(name="hull", mesh=2),
                         dict(name="tall", mesh=3), dict(name="wall", mesh=4)]
        def quad(y0, y1, x):
            pos = [(x * 100.0 - 20, y0, 0.0), (x * 100.0 + 20, y0, 0.0), (x * 100.0 + 20, y1, 0.0), (x * 100.0 - 20, y1, 0.0)]
            return pos, [0, 1, 2, 0, 2, 3]
        for name, (pos, idx) in (("floor", ([(-50.0, 0.0, -50.0), (-50.0, 0.0, 450.0), (450.0, 0.0, 450.0), (450.0, 0.0, -50.0)], [0, 1, 2, 0, 2, 3])),
                                 ("beam", quad(120.0, 160.0, 1)), ("hull", quad(-300.0, -10.0, 3)), ("tall", quad(100.0, 500.0, 4)),
                                 ("wall", quad(50.0, 150.0, 7))):
            g.j["meshes"].append(dict(name=name, primitives=[dict(attributes=dict(POSITION=g.acc(pos, "VEC3", minmax=True)), indices=g.acc(idx, "SCALAR", 5125, 34963))]))
        g.j["scenes"][0]["nodes"] = [0]
        for k in ("textures", "images"):
            if not g.j[k]:
                del g.j[k]
        path = os.path.join(tempfile.mkdtemp(), "s.glb")
        g.save(path)
        walk = {(x, 0) for x in range(5)}
        self.assertEqual(sorted(S.under_clearance(path, walk, 0, (0, 0), 0.0, 0.25, 2.0)), ["beam", "tall"], "listed today")
        cut = scene_ground.cut_walk_band(path, walk, 0, (0, 0), 0.0, 0.25, 2.0)
        self.assertEqual(cut, {"beam": 2, "tall": 2}, "the two triangles of each wall over a walkable cell are cut; the hull, the floor and the wall over cell 7 (not walkable) stay")
        self.assertEqual(S.under_clearance(path, walk, 0, (0, 0), 0.0, 0.25, 2.0), {}, "nothing stands in the walk band over a walkable cell any more")
        self.assertEqual(sorted(S.ground_parts(path, -1e9, 1e9, up=False)).__len__(), 3, "the hull, the floor and the far wall still draw")
        self.assertEqual(scene_ground.cut_walk_band(path, walk, 0, (0, 0), 0.0, 0.25, 2.0), {}, "cutting twice cuts nothing more")

    def test_a_scene_with_no_ground_under_the_walkable_cells_stops(self):
        path = made_scene({(50, 50)})
        with self.assertRaisesRegex(SystemExit, "no part of the scene's ground covers a walkable cell: no part to take the ground from"):
            S.fill_parts(S.ground_parts(path), {(0, 0)}, set(), 0, (0, 0))


if __name__ == "__main__":
    unittest.main()
