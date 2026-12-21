"""The shore rule's ground fill (shore_ground.py, wet_rules.plan W1): a filled quad is the ground beside it, closed to it, never over it. Made shores, no game files."""
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import harbour_rules as hr  # noqa: E402
import wet_rules  # noqa: E402

GROUND = dict(kind=1, shader='FieldGroundShader01', tex=[], cloud=-1)
SHADER = dict(kind=5, shader='FieldOceanShader07', tex=[], cloud=-1)
MAT = 'grass01_com_grass04_com|grass04_com'
ROOT = 3.0                       # the model's own offset: the ground's picture is (x + ROOT) / 3, never x / 3


def uv0(x, z):
    return ((x + ROOT) / 3.0, -z / 3.0)


def uv1(x, z):
    return (x / 10.0, z / 10.0)


def tint(x, z):
    return (0.2 + 0.1 * x, 0.5, 0.2, 1.0)


def ground_file(folder, quads, name='ground.glb', material=MAT, extras=GROUND, tinted=True):
    """quads [(x0, x1, z0, z1, y)] of Let's Go's own ground: the field ground shader, a vertex tint, two picture sets."""
    g = gf2glb.GLB()
    mi = g.material(material, None, False, False, extras=extras)
    pos, nrm, a, b, col, idx = [], [], [], [], [], []
    for x0, x1, z0, z1, y in quads:
        base = len(pos)
        for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1)):
            pos.append((x, y, z))
            nrm.append((0.0, 1.0, 0.0))
            a.append(uv0(x, z))
            b.append(uv1(x, z))
            col.append(tint(x, z))
        idx += [base, base + 2, base + 1, base, base + 3, base + 2]
    at = dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nrm, 'VEC3'), TEXCOORD_0=g.acc(a, 'VEC2'))
    if tinted:
        at['TEXCOORD_1'] = g.acc(b, 'VEC2')
        at['COLOR_0'] = g.acc(col, 'VEC4')
    g.j['meshes'].append(dict(primitives=[dict(attributes=at, indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)]))
    g.j['nodes'].append(dict(name='ground', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    path = os.path.join(folder, name)
    g.save(path)
    return path


def cells_file(folder, cells, name, material=MAT, kind=1):
    """Flat quads [(cx, cz, y)], one cell each, kind `kind` (1 ground, 5 water)."""
    g = gf2glb.GLB()
    mi = g.material(material, None, False, True, extras=dict(kind=kind, shader='FieldGroundShader01' if kind == 1 else 'FieldOceanShader07', tex=[], cloud=-1))
    pos, idx = [], []
    for cx, cz, y in cells:
        base = len(pos)
        pos += [(cx + dx, y, cz + dz) for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5))]
        idx += [base, base + 2, base + 1, base, base + 3, base + 2]
    uvs = [(0.25 * p[0], 0.25 * p[2]) for p in pos]
    g.j['meshes'].append(dict(primitives=[dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'),
                                                               TEXCOORD_0=g.acc(uvs, 'VEC2')),
                                               indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)]))
    g.j['nodes'].append(dict(name='n', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    path = os.path.join(folder, name)
    g.save(path)
    return path


def wet_file(folder, cells, y=0.0):
    """What harbour_rules.write_walk writes for filled cells: a plain material, one quad a cell, a picture rate and nothing of the ground's look."""
    path = os.path.join(folder, 'wet.glb')
    grid = [[y] * 12 for _ in range(4)]
    hr.write_walk(path, [(c, MAT) for c in cells], {}, [], grid, 1)
    return path


def read(path):
    import shore_ground
    return shore_ground.read_prims(path)


class ShoreGround(unittest.TestCase):
    def folder(self):
        return tempfile.mkdtemp()

    def test_the_filled_quad_wears_the_grounds_own_material_tint_and_pictures(self):
        import shore_ground
        f = self.folder()
        ground = ground_file(f, [(-0.5, 2.5, -0.5, 0.5, 0.0)])
        wet = wet_file(f, [(3, 0)])
        before = read(wet)[0]
        self.assertIsNone(before['lg'], "the made quad is a plain material: the fault")
        shore_ground.dress(wet, [ground])
        prim = read(wet)[0]
        self.assertEqual((prim['lg'] or {}).get('shader'), 'FieldGroundShader01', "the ground's shader")
        self.assertEqual(prim['name'], MAT)
        for p, u, v, c in zip(prim['pos'], prim['uv0'], prim['uv1'], prim['col']):
            self.assertAlmostEqual(u[0], uv0(p[0], p[2])[0], 4, "the picture goes on from the ground's, the model's offset included")
            self.assertAlmostEqual(u[1], uv0(p[0], p[2])[1], 4)
            self.assertAlmostEqual(v[0], uv1(p[0], p[2])[0], 4)
            self.assertAlmostEqual(c[0], tint(min(p[0], 2.5), p[2])[0], 3, "the tint is the ground's, held at its edge where the quad goes past it")

    def test_the_quad_reaches_the_grounds_real_edge(self):
        import shore_ground
        f = self.folder()
        ground = ground_file(f, [(-0.5, 2.4, -0.5, 0.5, 0.0)])         # the ground's own edge is 0.1 short of the cell line 2.5
        wet = wet_file(f, [(3, 0)])
        self.assertAlmostEqual(min(p[0] for p in read(wet)[0]['pos']), 2.5)
        got = shore_ground.dress(wet, [ground])
        self.assertAlmostEqual(min(p[0] for p in read(wet)[0]['pos']), 2.4, 4, "no strip between the ground and the filled cell")
        self.assertGreater(got['stitched'], 0)

    def test_a_step_of_a_quarter_or_more_is_left_a_step(self):
        import shore_ground
        f = self.folder()
        ground = ground_file(f, [(-0.5, 2.4, -0.5, 0.5, 0.3)])         # 0.3 higher than the quad: a step (a bank's), never closed by a slanted quad
        wet = wet_file(f, [(3, 0)])
        shore_ground.dress(wet, [ground])
        self.assertAlmostEqual(min(p[0] for p in read(wet)[0]['pos']), 2.5)

    def test_a_quad_over_the_ground_it_repeats_is_not_written(self):
        import shore_ground
        f = self.folder()
        ground = ground_file(f, [(-0.5, 3.5, -0.5, 0.5, 0.0)])         # the ground is under the cell already
        wet = wet_file(f, [(3, 0)], y=0.0)                              # the quad stands 0.004 over it
        got = shore_ground.dress(wet, [ground])
        self.assertEqual(got['left'], 0)
        self.assertFalse(os.path.exists(wet), "nothing left of the file")
        self.assertGreater(got['dropped'], 0)

    def test_a_quad_under_the_ground_is_not_written_and_one_with_no_ground_is(self):
        import shore_ground
        f = self.folder()
        ground = ground_file(f, [(-0.5, 3.5, -0.5, 0.5, 0.0)])
        wet = wet_file(f, [(3, 0), (6, 0)], y=-0.3)                     # (3,0) lies under it, (6,0) has none beside it
        got = shore_ground.dress(wet, [ground])
        xs = [p[0] for pr in read(wet) for p in pr['pos']]
        self.assertEqual(got['left'] > 0, True)
        self.assertGreater(min(xs), 5.4, "only the cell with no ground of its own is left")

    def test_a_walked_cell_two_deep_in_the_shore_takes_the_land_level_not_the_water_top(self):
        # Pallet's (7,16): row 1 is walkable cells over Let's Go's water with dry land behind; row 2 touches the water cells (row 3, which Let's Go's water leaves bare: a ground of its own there) and, as the rings ran,
        # found only water to take its level from (-0.5, the water's top) beside row 1's 0.0: a pit one cell deep.
        f = self.folder()
        tiles = ['.....', '.....', '.....', 'WWWWW']
        land = cells_file(f, [(x, 0, 0.0) for x in range(5)] + [(x, z, -0.8) for x in range(5) for z in (1, 2, 3)], 'land.glb')
        water = cells_file(f, [(x, z, -0.5) for x in range(5) for z in (1, 2)], 'water.glb', material='sea_com', kind=5)
        grid = [[0.0] * 5 for _ in range(4)]
        fm = dict(id='t', tiles=tiles, cells=[0] * 20, map_type='MAP_TYPE_CITY')
        got = wet_rules.plan(fm, [land, water], grid, 1)
        levels = {c: lv for c, lv, _ in got['raised']}
        self.assertEqual(sorted(levels)[:1], [(0, 1)])
        for c in [(x, 2) for x in range(5)]:
            self.assertGreater(levels[c], -0.2, "%s stands at the land beside it, not at the water's top: %s" % (c, levels[c]))

    def test_a_walked_cell_under_a_models_pond_takes_the_walked_land_beside_it_not_the_blocked_pit_round_it(self):
        # fuchsia-pen: the Kangaskhan pen is land to FireRed (walkable cells) but Let's Go draws a pond there, walled in logs: the walls' cells FireRed blocks keep the model's pit
        # (-1.26). The pen's cells took the LOWEST level of every cell beside them, the blocked pit included, so the land was dug to the pond's bed with no water over it
        # (the water is cut to FireRed's water cells). They take the level of the cells FireRed lets one walk beside them: no dig where FireRed has land.
        f = self.folder()
        tiles = ['.....', 'X...X', 'XXXXX']
        pit = -1.26
        land = cells_file(f, [(x, 0, 0.0) for x in range(5)] + [(x, z, pit) for x in range(5) for z in (1, 2)], 'land.glb')
        water = cells_file(f, [(x, 1, -0.5) for x in (1, 2, 3)], 'water.glb', material='sea_com', kind=5)
        grid = [[0.0] * 5, [pit] * 5, [pit] * 5]
        fm = dict(id='t', tiles=tiles, cells=[0] * 15, map_type='MAP_TYPE_CITY')
        got = wet_rules.plan(fm, [land, water], grid, 1)
        levels = {c: lv for c, lv, _ in got['raised']}
        for c in [(1, 1), (2, 1), (3, 1)]:
            self.assertIn(c, levels)
            self.assertGreater(levels[c], -0.2, "%s is land to FireRed: it stands at the walked land beside it, not in the blocked pit: %s" % (c, levels[c]))

    def _dug_plan(self, rows, map_type='MAP_TYPE_CITY', tiles=None):
        """plan() of a map whose land file has `rows` of ground heights (one per cell) and no water anywhere."""
        f = self.folder()
        h, w = len(rows), len(rows[0])
        land = cells_file(f, [(x, z, rows[z][x]) for z in range(h) for x in range(w)], 'land.glb')
        fm = dict(id='t', tiles=tiles or ['.' * w] * h, cells=[0] * (w * h), map_type=map_type)
        return wet_rules.plan(fm, [land], [list(r) for r in rows], 1)

    def test_a_dry_basin_the_model_digs_on_walked_land_takes_the_land_beside_it(self):
        # fuchsia-strip: Fuchsia's wood-walled basin at (8..10,37): FireRed lets one walk there, the land round it stands at 0.24, the model's floor at -0.26, and there is
        # no water over it (so the pen rule never saw it). A walked cell with no way out of its hollow under the land round it is land, never a dig.
        rows = [[0.24] * 5, [0.24, -0.26, -0.26, -0.26, 0.24], [0.24] * 5]
        got = self._dug_plan(rows)
        levels = {c: lv for c, lv, _ in got['raised']}
        self.assertEqual(sorted(got['dug']), [(1, 1), (2, 1), (3, 1)])
        for c in got['dug']:
            self.assertAlmostEqual(levels[tuple(c)], 0.24, places=2, msg="%s stands at the land beside it: %s" % (c, levels))

    def test_a_dry_basin_with_a_step_in_its_floor_is_one_hollow(self):
        rows = [[0.24] * 6, [0.24, 0.06, -0.07, -0.06, 0.12, 0.24], [0.24] * 6]
        self.assertEqual(sorted(self._dug_plan(rows)['dug']), [(1, 1), (2, 1), (3, 1), (4, 1)])

    def test_a_hollow_with_a_behaviour_of_its_own_is_left(self):
        # FireRed's own basins and slopes (rock stairs 0x2a, a bike slope, a cave mouth) carry a behaviour: Ruin Valley's and Route 17's hollows stay.
        f = self.folder()
        rows = [[0.24] * 5, [0.24, -0.26, -0.26, -0.26, 0.24], [0.24] * 5]
        land = cells_file(f, [(x, z, rows[z][x]) for z in range(3) for x in range(5)], 'land.glb')
        for code, dug in ((0x00, 3), (0x02, 3), (0x2a, 0), (0x1b, 0)):
            beh = [0] * 15
            beh[7] = code
            fm = dict(id='t', tiles=['.....'] * 3, cells=[0] * 15, map_type='MAP_TYPE_CITY', behaviors=beh)
            self.assertEqual(len(wet_rules.plan(fm, [land], [list(r) for r in rows], 1)['dug']), dug, hex(code))

    def test_a_slope_a_big_valley_a_cave_floor_and_a_row_open_to_the_edge_are_not_dug(self):
        slope = [[0.4 - 0.1 * x for x in range(5)] for _ in range(3)]
        self.assertEqual(self._dug_plan(slope)['dug'], [])
        valley = [[0.24] * 7] + [[0.24] + [-0.26] * 5 + [0.24]] * 3 + [[0.24] * 7]       # 15 cells: a valley of the map
        self.assertEqual(self._dug_plan(valley)['dug'], [])
        pit = [[0.24] * 5, [0.24, -0.26, -0.26, -0.26, 0.24], [0.24] * 5]
        self.assertEqual(self._dug_plan(pit, map_type='MAP_TYPE_UNDERGROUND')['dug'], [])
        edge = [[0.24] * 5, [-0.26, -0.26, 0.24, 0.24, 0.24], [0.24] * 5]       # opens onto the map's edge: a way out at its own level
        self.assertEqual(self._dug_plan(edge)['dug'], [])
        deep = [[0.24] * 5, [0.24, -1.26, -1.26, -1.26, 0.24], [0.24] * 5]       # 1.5 under: a place FireRed built sunk, not a dig
        self.assertEqual(self._dug_plan(deep)['dug'], [])

    def test_a_hollow_of_the_games_own_made_ground_is_no_dug_cell(self):
        # Ruin Valley (1.3.1): a Sevii map's ground is made by the game (sevii_floor_grass), none of it is Let's Go's, and its slopes hold small hollows. The rule is for a pit Let's Go's
        # ground digs; here it found no ground of Let's Go's beside the cells to take a level from and stopped the whole import.
        f = self.folder()
        rows = [[0.24] * 5, [0.24, -0.26, -0.26, -0.26, 0.24], [0.24] * 5]
        made = cells_file(f, [(x, z, rows[z][x]) for z in range(3) for x in range(5)], 'made.glb', material='sevii_floor_grass')
        fm = dict(id='t', tiles=['.....'] * 3, cells=[0] * 15, map_type='MAP_TYPE_ROUTE')
        got = wet_rules.plan(fm, [made], [list(r) for r in rows], 1)
        self.assertEqual((got['dug'], got['raised']), ([], []))

    def test_a_dug_cell_with_no_ground_of_lets_gos_beside_it_stays_as_it_is(self):
        # the pit is Let's Go's, the land round it the game's own: nothing to take a level and a ground from, and the cell is dry, so it stays; a cell under water still stops with its name.
        f = self.folder()
        rows = [[0.24] * 5, [0.24, -0.26, -0.26, -0.26, 0.24], [0.24] * 5]
        pit = [(1, 1), (2, 1), (3, 1)]
        made = cells_file(f, [(x, z, 0.24) for z in range(3) for x in range(5) if (x, z) not in pit], 'made.glb', material='sevii_floor_grass')
        own = cells_file(f, [(x, z, -0.26) for x, z in pit], 'own.glb')
        fm = dict(id='t', tiles=['.....'] * 3, cells=[0] * 15, map_type='MAP_TYPE_ROUTE')
        got = wet_rules.plan(fm, [made, own], [list(r) for r in rows], 1)
        self.assertEqual((got['dug'], got['raised']), ([], []))

    def test_a_t_junction_between_two_filled_cells_is_no_outer_edge(self):
        # cell A (x 0..1) is two triangles, cell B (x 1..2) is cut finer along the shared line x = 1; a short ground edge stands 0.1 off that line, beside the T vertex:
        # the shared line's vertices are inside the filled area and stay where they are, the true outer edge (x = 2) has no ground near.
        import shore_ground

        class Edge:
            def boundary(self):
                return [((0.9, 0.45), (0.9, 0.55), (0.0, 0.0))]
        y = 0.0
        tris = [[[0, y, 0], [1, y, 0], [1, y, 1]], [[0, y, 0], [1, y, 1], [0, y, 1]],
                [[1, y, 0], [2, y, 0], [2, y, 0.5]], [[1, y, 0], [2, y, 0.5], [1, y, 0.5]],
                [[1, y, 0.5], [2, y, 0.5], [2, y, 1]], [[1, y, 0.5], [2, y, 1], [1, y, 1]]]
        shore_ground.stitch(tris, Edge())
        self.assertEqual([v for t in tris for v in t if abs(v[0] - 0.9) < 1e-9], [], "no vertex on the shared line is pulled")
        self.assertIn([1, y, 0.5], [v for t in tris for v in t], "the T vertex stays")


if __name__ == '__main__':
    unittest.main()
