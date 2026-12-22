"""The wet rules (wet_rules.py) on a small made map and made scenes, no game files."""
import json
import math
import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb_merge  # noqa: E402
import gf2glb  # noqa: E402
import harbour_rules as hr  # noqa: E402
import scenery_kinds  # noqa: E402
import standing_glb  # noqa: E402
import wet_rules  # noqa: E402

SHADER = dict(kind=5, shader='FieldOceanShader07', tex=[], cloud=-1)


def water_cover(paths, cell):
    """The area of every water-material triangle of `paths` that lies on the cell (a unit square about its centre), added up: 1.0 = exactly one sheet over all of it."""
    def clip(poly, lo, hi, axis):
        out = []
        for i, a in enumerate(poly):
            b = poly[(i + 1) % len(poly)]
            ia, ib = a[axis] >= lo, b[axis] >= lo
            if ia != ib:
                u = (lo - a[axis]) / (b[axis] - a[axis])
                out.append((a[0] + u * (b[0] - a[0]), a[1] + u * (b[1] - a[1])))
            if ib:
                out.append(b)
        return out
    area = 0.0
    for path in paths:
        for mat, tri, _ in hr.triangles_uv(path):
            if not mat.startswith('sea_com'):
                continue
            poly = [(v[0], v[2]) for v in tri]
            for axis, lo, hi in ((0, cell[0] - 0.5, cell[0] + 0.5), (1, cell[1] - 0.5, cell[1] + 0.5)):
                poly = clip(poly, lo, hi, axis)
                poly = [(-x, y) if axis == 0 else (x, -y) for x, y in poly]
                poly = clip(poly, -hi, -lo, axis)
                poly = [(-x, y) if axis == 0 else (x, -y) for x, y in poly]
                if len(poly) < 3:
                    break
            if len(poly) >= 3:
                area += abs(sum(poly[i][0] * poly[(i + 1) % len(poly)][1] - poly[(i + 1) % len(poly)][0] * poly[i][1] for i in range(len(poly)))) / 2
    return area

def fm_of(rows):
    return dict(id='t', tiles=rows, cells=[0] * (len(rows) * len(rows[0])), map_type='MAP_TYPE_CITY')


def ground_scene(folder, cells, grid):
    path = os.path.join(folder, 'ground.glb')
    hr.write_walk(path, [((x, 0), 'grass01_com') for x in cells], {}, [], grid, 1)
    return path


def water_scene(folder, cells, level, material='sea_com', extras=SHADER, color=None, east=None, flip=False, one=False, name='water.glb'):
    """A water file the way Let's Go's is: one quad per cell at `level`, a material with the water kind's extras."""
    path = os.path.join(folder, name)
    g = gf2glb.GLB()
    mi = g.material(material, None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=extras)
    pos, uvs, idx = [], [], []
    for cx in ([(cells[0], cells[-1])] if one else [(c, c) for c in cells]):
        base = len(pos)
        for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)):
            px = (cx[1] if dx > 0 else cx[0]) + dx if not (east is not None and dx > 0 and cx[1] == cells[-1]) else east
            pos.append((px, level, dz))
            uvs.append((0.25 * px, 0.25 * dz))
        idx += [base, base + 3, base + 1, base + 1, base + 3, base + 2] if flip else [base, base + 2, base + 1, base, base + 3, base + 2]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc(uvs, 'VEC2')),
                indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    if color:
        prim['attributes']['COLOR_0'] = g.acc([color] * len(pos), 'VEC4')
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='water', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)
    return path


class Wet(unittest.TestCase):
    def made(self, ground, water, tiles, level=0.5, extras=SHADER):
        folder = tempfile.mkdtemp()
        grid = [[0.0] * (len(tiles[0]) + 2)]
        return folder, [ground_scene(folder, ground, grid), water_scene(folder, water, level, extras=extras)], grid

    def test_a_walkable_cell_under_water_is_raised_to_its_neighbours_level_in_their_ground(self):
        tiles = ['.....']
        _, files, grid = self.made(range(5), [2], tiles)
        got = wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertEqual(got['raised'], [((2, 0), 0.0, 'grass01_com')])
        self.assertEqual(got['dry'], set())

    def kinded(self, folder, quads, name='kinded.glb'):
        """A ground file whose materials carry Let's Go kinds: quads [(x, material, kind, y)], one cell each, with a picture rate."""
        g = gf2glb.GLB()
        by = {}
        for x, mat, kind, y in quads:
            by.setdefault((mat, kind), []).append((x, y))
        prims = []
        for (mat, kind), cells in sorted(by.items()):
            mi = g.material(mat, None, False, True, extras=dict(kind=kind, shader='FieldGroundShader01', tex=[], cloud=-1))
            pos, uvs, idx = [], [], []
            for x, y in cells:
                b = len(pos)
                for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)):
                    pos.append((x + dx, y, dz))
                    uvs.append((0.25 * (x + dx), 0.25 * dz))
                idx += [b, b + 2, b + 1, b, b + 3, b + 2]
            prims.append(dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc(uvs, 'VEC2')),
                              indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4))
        g.j['meshes'].append(dict(primitives=prims))
        g.j['nodes'].append(dict(name='land', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        path = os.path.join(folder, name)
        g.save(path)
        return path

    def test_a_raised_cell_wears_the_ground_never_a_card_lying_on_it(self):
        # GRASS-TUFTS E: the dry cells beside the water have a grass card (kind 4, higher) over the ground (kind 1): the raised cell wears the ground.
        tiles = ['.....']
        folder = tempfile.mkdtemp()
        grid = [[0.0] * 7]
        land = self.kinded(folder, [(x, 'grass01_com', 1, 0.0) for x in range(5)] + [(x, 'grass_s03', 4, 0.05) for x in (1, 3)])
        files = [land, water_scene(folder, [2], 0.5)]
        got = wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertEqual([m for _, _, m in got['raised']], ['grass01_com'])
        # A cell with only a kind-0 deck beside it still gives the deck.
        folder = tempfile.mkdtemp()
        land = self.kinded(folder, [(x, 'grass01_com', 1, 0.0) for x in (0, 2, 4)] + [(x, 'bridge01_com', 0, 0.0) for x in (1, 3)])
        files = [land, water_scene(folder, [2], 0.5)]
        got = wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertEqual([m for _, _, m in got['raised']], ['bridge01_com'])

    def test_a_walkable_cell_among_water_cells_is_raised_to_the_water_not_to_the_bed_beside_it(self):
        # water-flood (Seafoam B3F): the pool's cells are FireRed water over a bed ground at -2.0; a walkable cell in the pool took that bed's level and stayed under the
        # sheet. Neighbours that are FireRed water are a bed, not land to take a level from: with no land beside it the cell comes up to the water's own level.
        tiles = ['WW.WW']
        folder = tempfile.mkdtemp()
        grid = [[-2.0] * 7]
        ground = ground_scene(folder, range(5), grid)
        water = water_scene(folder, [2], 0.5)
        got = wet_rules.plan(fm_of(tiles), [ground, water], grid, 1)
        self.assertEqual(got['raised'], [((2, 0), 0.5, 'grass01_com')])

    def test_a_quad_added_over_a_lake_cell_stands_at_the_level_of_the_lakes_other_sheets_and_the_sea_is_untouched(self):
        # lake-quad-level (Route 24): the lake's sheets stand at 0.5 but one sheet is left at 0.44, the nearest to the cell no sheet covers; the added quad took
        # the 0.44 and the river had a step of 0.06 across it. One body, one level: with the lake's level known the quad takes the body's highest sheet.
        tiles = ['WWWW']
        folder = tempfile.mkdtemp()
        grid = [[-2.0] * 6]
        ground = ground_scene(folder, range(4), grid)
        high = water_scene(folder, [0, 1], 0.5, name='high.glb')
        low = water_scene(folder, [2], 0.44, name='low.glb')
        lake = wet_rules.plan(fm_of(tiles), [ground, high, low], grid, 1, lakes=[0.5])
        self.assertEqual([(c, round(y, 3)) for c, y, _ in lake['water']], [((3, 0), 0.5)], 'a lake: the body\'s level')
        sea = wet_rules.plan(fm_of(tiles), [ground, high, low], grid, 1)
        self.assertEqual([(c, round(y, 3)) for c, y, _ in sea['water']], [((3, 0), 0.44)], 'no lake (the sea): as before')
        far = water_scene(folder, [2], 0.3, name='far.glb')
        apart = wet_rules.plan(fm_of(tiles), [ground, high, far], grid, 1, lakes=[0.5])
        self.assertEqual([(c, round(y, 3)) for c, y, _ in apart['water']], [((3, 0), 0.3)], 'a sheet 0.2 under is another water: not moved')
        two = wet_rules.plan(fm_of(['WW.W']), [ground, high, low], grid, 1, lakes=[0.5])
        self.assertTrue(all(y != 0.5 for c, y, _ in two['water'] if c == (3, 0)), 'a cell of another body does not take this body\'s level')

    def test_land_beside_a_water_cell_still_gives_the_level_when_a_bed_is_also_beside_it(self):
        tiles = ['W..WW']
        folder = tempfile.mkdtemp()
        grid = [[-2.0, 0.0, 0.0, -2.0, -2.0, -2.0, -2.0]]
        ground = ground_scene(folder, range(5), grid)
        water = water_scene(folder, [2], 0.5)
        got = wet_rules.plan(fm_of(tiles), [ground, water], grid, 1)
        self.assertEqual(got['raised'][0][1], 0.0, 'cell 1 is land: the cell takes its level, as before')

    def pen(self, tiles, pit, behaviors=None):
        """kp-fuchsia-pen: a made 5x5 map, ground 0 everywhere but the middle cell, which the model digs to `pit`; no water."""
        folder = tempfile.mkdtemp()
        grid = [[0.0] * 7 for _ in range(7)]
        grid[2][2] = pit
        path = os.path.join(folder, 'ground.glb')
        hr.write_walk(path, [((x, z), 'grass01_com') for z in range(5) for x in range(5)], {}, [], grid, 1)
        fm = fm_of(tiles)
        if behaviors:
            fm['behaviors'] = behaviors
        return wet_rules.plan(fm, [path], grid, 1)

    WALLED = ['.....', '.XXX.', '.X.X.', '.XXX.', '.....']

    def test_a_walkable_pocket_walled_in_takes_the_level_of_the_land_beyond_its_wall(self):
        # kp-fuchsia-pen: Kangaskhan's pen is walkable cells inside log walls, the model's pit (-1.26) under them, the land beyond the wall at -0.26: no water
        # over it, no way out to drain to. FireRed has flat land there.
        got = self.pen(self.WALLED, -1.0)
        self.assertEqual(got['raised'], [((2, 2), 0.0, 'grass01_com')], "the pocket takes the walked land across its wall, in that land's ground")

    def test_a_pen_partly_under_a_water_sheet_is_still_one_walled_pocket(self):
        # Fuchsia's Kangaskhan pen: two cells walled in, a water sheet of Let's Go's over one of them, the other dry: both take the land's level
        folder = tempfile.mkdtemp()
        tiles = ['......', '.XXXX.', '.X..X.', '.XXXX.', '......']
        grid = [[0.0] * 6 for _ in range(5)]
        grid[2][2] = grid[2][3] = -1.0
        path = os.path.join(folder, 'ground.glb')
        hr.write_walk(path, [((x, z), 'grass01_com') for z in range(5) for x in range(6)], {}, [], grid, 1)
        g = gf2glb.GLB()
        mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=SHADER)
        pos = [(1.5, -0.5, 1.5), (2.5, -0.5, 1.5), (2.5, -0.5, 2.5), (1.5, -0.5, 2.5)]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(p[0], p[2]) for p in pos], 'VEC2')),
                    indices=g.acc([0, 2, 1, 0, 3, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='water', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        water = os.path.join(folder, 'water.glb')
        g.save(water)
        got = wet_rules.plan(fm_of(tiles), [path, water], grid, 1)
        self.assertEqual(sorted((c, y) for c, y, _ in got['raised']), [((2, 2), 0.0), ((3, 2), 0.0)])

    def test_the_wall_cells_in_the_pens_pit_come_up_with_it(self):
        # pit-walls (BUG-f9d22097): Fuchsia's pens are one hole, walls and all; the pocket raised alone left a black ditch along the walls
        folder = tempfile.mkdtemp()
        grid = [[0.0] * 7 for _ in range(7)]
        for z in (1, 2, 3):
            for x in (1, 2, 3):
                grid[z][x] = -1.0
        path = os.path.join(folder, 'ground.glb')
        hr.write_walk(path, [((x, z), 'grass01_com') for z in range(5) for x in range(5)], {}, [], grid, 1)
        got = wet_rules.plan(fm_of(self.WALLED), [path], grid, 1)
        self.assertEqual(sorted((c, y) for c, y, _ in got['raised']), [((x, z), 0.0) for x in (1, 2, 3) for z in (1, 2, 3)])

    def test_a_walled_pool_in_a_pit_has_its_walls_raised_and_its_sheet_brought_under_the_land(self):
        folder = tempfile.mkdtemp()
        tiles = ['.....', '.XXX.', '.XWX.', '.XXX.', '.....']
        grid = [[0.0] * 7 for _ in range(7)]
        for z in (1, 2, 3):
            for x in (1, 2, 3):
                grid[z][x] = -1.0
        path = os.path.join(folder, 'ground.glb')
        hr.write_walk(path, [((x, z), 'grass01_com') for z in range(5) for x in range(5)], {}, [], grid, 1)
        g = gf2glb.GLB()
        mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=SHADER)
        pos = [(1.5, 0.5, 1.5), (2.5, 0.5, 1.5), (2.5, 0.5, 2.5), (1.5, 0.5, 2.5)]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(p[0], p[2]) for p in pos], 'VEC2')),
                    indices=g.acc([0, 2, 1, 0, 3, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='water', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        water = os.path.join(folder, 'water.glb')
        g.save(water)
        fm = fm_of(tiles)
        walls = wet_rules.pit_walls(fm, grid, 1, wet_rules.walled_pools(fm))
        self.assertEqual(sorted(walls), sorted((x, z) for x in (1, 2, 3) for z in (1, 2, 3) if (x, z) != (2, 2)), "the pool's floor is its bed")
        self.assertEqual(wet_rules.sink_pool_water(fm, [path, water], grid, 1, lambda *a: None), [water])
        self.assertEqual({round(v[1], 3) for _, t in hr.triangles(water) for v in t} if hasattr(hr, 'triangles') else {round(v[1], 3) for _, t, _uv in hr.triangles_uv(water) for v in t}, {-0.1})
        self.assertEqual(wet_rules.sink_pool_water(fm, [path, water], grid, 1, lambda *a: None), [], 'once under the land, it stays')

    def test_a_pens_pool_is_brought_down_though_another_water_stands_at_the_same_height_away_from_it(self):
        """BUG-f9d22097, Fuchsia's west pond: the sheet stood 0.83 over the ground round the pen, one looked under its edge into the pit, and the rule
        left it because water at that height also lay at (15, 8): a body of its own, which stays where it is."""
        folder = tempfile.mkdtemp()
        tiles = ['............', '.XXX........', '.XWX........', '.XXX........', '............']
        grid = [[0.0] * 12 for _ in range(5)]
        for z in (1, 2, 3):
            for x in (1, 2, 3):
                grid[z][x] = -1.0
        path = os.path.join(folder, 'ground.glb')
        hr.write_walk(path, [((x, z), 'grass01_com') for z in range(5) for x in range(12)], {}, [], grid, 1)
        g = gf2glb.GLB()
        mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=SHADER)
        pos = [(x, 0.5, z) for x0 in (1.5, 8.5) for x, z in ((x0, 1.5), (x0 + 1, 1.5), (x0 + 1, 2.5), (x0, 2.5))]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 8, 'VEC3'), TEXCOORD_0=g.acc([(q[0], q[2]) for q in pos], 'VEC2')),
                    indices=g.acc([0, 2, 1, 0, 3, 2, 4, 6, 5, 4, 7, 6], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='water', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        water = os.path.join(folder, 'water.glb')
        g.save(water)
        self.assertEqual(wet_rules.sink_pool_water(fm_of(tiles), [path, water], grid, 1, lambda *a: None), [water])
        got = {(round(v[0]) > 5, round(v[1], 3)) for _, t, _uv in hr.triangles_uv(water) for v in t}
        self.assertEqual(got, {(False, -0.1), (True, 0.5)})

    def test_a_walled_pocket_that_is_not_under_the_land_beyond_is_left_alone(self):
        self.assertEqual(self.pen(self.WALLED, 0.05)['raised'], [])
        self.assertEqual(self.pen(self.WALLED, -0.05)['raised'], [], "a hair under the land: not a pit")
        self.assertEqual(self.pen(self.WALLED, -0.3)['raised'], [], "a shallow step (Indigo Plateau's walled cells, 0.25): kept")
        self.assertEqual(self.pen(self.WALLED, -1.0, behaviors=[0] * 12 + [0x10] + [0] * 12)['raised'], [], "a behaviour of its own: FireRed built that hollow")

    def test_a_pocket_with_a_way_out_is_not_a_walled_pocket(self):
        got = self.pen(['.....', '.XXX.', '.X.X.', '.X.X.', '.....'], -1.0)
        self.assertEqual(got['raised'], [], "a gap in the wall joins the pocket to the open ground: it drains there, as before")

    def test_a_dip_at_the_shore_is_raised_to_the_water_when_the_land_inland_is_not_below_it(self):
        # water-flood (Vermilion): a land cell at the water's edge lay 0.1 .. 0.8 under the sea beside it while the land one cell further in was dry: a dip at the shore.
        tiles = ['..W']
        folder = tempfile.mkdtemp()
        grid = [[0.0, -1.0, -0.5, 0.0, 0.0]]
        ground = ground_scene(folder, range(3), grid)
        water = water_scene(folder, [2], -0.5)
        got = wet_rules.plan(fm_of(tiles), [ground, water], grid, 1)
        # one height for a raised shore cell: the water's top + 0.12 (the sea rule's bank). Land at the water's own height lies in the sheet's plane and reads as flooded.
        self.assertIn(((1, 0), -0.38, 'grass01_com'), got['raised'], "the edge cell comes up to the water's top + 0.12, in the land's ground")
        self.assertEqual(got['lowland'], [])

    def test_land_that_is_low_inland_too_is_left_alone_and_named(self):
        # water-flood (Cinnabar): the edge cell and the land behind it are both under the sea's level: raising the edge would build a dyke round low ground. The
        # water's level is what is wrong there: the cells are left as they are and named (plan's 'lowland': cell, its level, the land inland's, the water's).
        tiles = ['..W']
        folder = tempfile.mkdtemp()
        grid = [[-1.0, -1.0, -0.5, 0.0, 0.0]]
        ground = ground_scene(folder, range(3), grid)
        water = water_scene(folder, [2], -0.5)
        got = wet_rules.plan(fm_of(tiles), [ground, water], grid, 1)
        self.assertEqual([c for c, _, _ in got['raised']], [])
        self.assertEqual(got['lowland'], [((1, 0), -1.0, -1.0, -0.5)])

    def test_apply_logs_the_low_ground_it_leaves_by_cell(self):
        tiles = ['..W']
        folder = tempfile.mkdtemp()
        grid = [[-1.0, -1.0, -0.5, 0.0, 0.0]]
        ground = ground_scene(folder, range(3), grid)
        water = water_scene(folder, [2], -0.5)
        json.dump(dict(res=1, width=3, height=1, grid=grid, ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(q)) for q in (ground, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        lines = []
        wet_rules.apply(folder, 't', fm_of(tiles), log=lines.append)
        self.assertTrue(any('water-flood' in l and '(1, 0)' in l for l in lines), lines)

    def test_an_inland_cell_that_is_itself_a_dip_at_the_shore_is_not_low_ground(self):
        # Vermilion (24, 25): its inland cell (25, 25) is a flooded edge cell too, raised by the same rule: the pair is a quay between two waters, not a dyke.
        tiles = ['W..W']
        folder = tempfile.mkdtemp()
        grid = [[-0.5, -1.0, -1.0, -0.5, 0.0, 0.0]]
        ground = ground_scene(folder, range(4), grid)
        water = water_scene(folder, [0, 3], -0.5)
        got = wet_rules.plan(fm_of(tiles), [ground, water], grid, 1)
        self.assertEqual(sorted(c for c, _, _ in got['raised']), [(1, 0), (2, 0)])
        self.assertEqual(got['lowland'], [])

    def test_a_pond_of_walkable_cells_is_resolved_outward_one_ring_at_a_time(self):
        tiles = ['.....']
        _, files, grid = self.made(range(5), [1, 2, 3], tiles)
        got = wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertEqual([c for c, _, _ in got['raised']], [(1, 0), (3, 0), (2, 0)], "the cells beside dry ground first, the middle one after them")

    def test_a_water_cell_with_dry_ground_is_drawn_in_the_files_own_water_at_its_level_and_one_under_water_is_not(self):
        tiles = ['..WW.']
        _, files, grid = self.made(range(5), [3], tiles, level=0.5)
        got = wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertEqual(got['dry'], {(2, 0)}, "cell 3 has Let's Go water over it, cell 2 has ground")
        self.assertEqual(got['water'], [((2, 0), 0.5, 'sea_com')], "the nearest water sample's own level and material")
        self.assertEqual(got['raised'], [((1, 0), 0.62, 'grass01_com'), ((4, 0), 0.62, 'grass01_com')], "SF-9h: the dry land beside this water stands over it (top + 0.12)")

    def test_a_map_with_no_water_of_the_shader_draws_no_water(self):
        tiles = ['..WW.']
        _, files, grid = self.made(range(5), [3], tiles, extras=dict(kind=6, shader='FieldWaterShader02', tex=[], cloud=-1))
        got = wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertEqual((got['dry'], got['water']), ({(2, 0)}, []), "foam is not the sea's body: no water to copy")

    def test_water_with_no_ground_under_it_is_the_games_own_ground_not_this_rule(self):
        tiles = ['.....']
        _, files, grid = self.made([0, 1, 3, 4], [2], tiles)
        got = wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertEqual((got['raised'], got['dry']), ([], set()), "cell 2 has water and no ground: a hole the game fills")

    def test_walkable_cells_under_water_with_no_cell_with_ground_beside_them_stop_by_name(self):
        tiles = ['...']
        _, files, grid = self.made(range(3), [0, 1, 2], tiles)
        with self.assertRaises(ValueError) as e:
            wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertIn('are under water and no cell with a ground', str(e.exception))
        self.assertIn('(0, 0)', str(e.exception))

    def test_the_water_file_holds_the_material_whole_the_quad_at_the_level_and_the_ground_above_it_is_cut(self):
        tiles = ['..W..']
        folder, files, grid = self.made(range(5), [3], tiles, level=-0.5)
        # the ground of cell 2 stands at 0, above the water level -0.5 of the nearest water sample (cell 3's): it is cut
        grid[0] = [0.0] * 7
        json.dump(dict(res=1, width=5, height=1, grid=grid, ponds=[dict(level=-0.12, cells=[[2, 0]])], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/ground.glb'), dict(path='letsgo/water.glb')])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        before = len(hr.triangles_uv(files[0]))
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        scenes = json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes']
        self.assertEqual([os.path.basename(e['path']) for e in scenes], ['ground.glb', 'water.glb', 't_water.glb', 't_bank.glb', 't_bed.glb'])      # design-banks: every land edge over the water has a face
        j, _ = glb_merge.read(os.path.join(folder, 't_water.glb'))
        self.assertEqual(j['materials'][0]['name'], 'sea_com')
        self.assertEqual(j['materials'][0]['extras']['lg']['shader'], 'FieldOceanShader07')
        self.assertEqual((j['accessors'][0]['min'], j['accessors'][0]['max']), ([1.5, -0.5, -0.5], [2.5, -0.5, 0.5]), "one quad on cell 2 at the water's level")
        self.assertEqual(len(hr.triangles_uv(files[0])), before - 2, "the two triangles of cell 2's ground are cut")
        self.assertEqual(json.load(open(os.path.join(folder, 't_height.json')))['ponds'], [], "the flat sheet is off the cell the water covers")
        self.assertEqual(scenes[0]['sha256'], __import__('hashlib').sha256(open(files[0], 'rb').read()).hexdigest(), "the cut file's hash is set")
        self.assertFalse(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None), "the step ran: the entries name the files")

    def test_a_bed_ground_more_than_a_step_under_a_firered_water_cell_is_cut_and_a_shallow_one_stays(self):
        # BUG-c3924eae: Pallet's pond is Let's Go's water at -0.5 over a bed ground at -2.0, which shows through the water's alpha as a dark
        # rectangle beside the FireRed cells with no ground under them. The bed goes (water over nothing, like the cells beside it); a ground
        # 0.3 under the water (a shallow shelf) stays.
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 5], [[0.0] * 8])
        bed = os.path.join(folder, 'bed.glb')
        shelf = os.path.join(folder, 'shelf.glb')
        hr.write_walk(bed, [((2, 0), 'grass01_com')], {}, [], [[-2.0] * 8], 1)
        hr.write_walk(shelf, [((3, 0), 'grass01_com')], {}, [], [[-0.8] * 8], 1)
        water = water_scene(folder, [2, 3], -0.5)
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, bed, shelf, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        self.assertEqual(len(hr.triangles_uv(bed)), 0, "the bed, 1.5 under the water of its cell, is cut")
        self.assertEqual(len(hr.triangles_uv(shelf)), 2, "a ground 0.3 under the water stays")
        self.assertEqual(len(hr.triangles_uv(dry)), 6, "the dry cells' ground is not touched")
        self.assertTrue(os.path.exists(os.path.join(folder, 't_water.glb')), "the water cell with no ground is still drawn as water")

    def test_every_cell_of_a_pond_has_a_flat_bed_under_its_water_for_the_cut_out_water_to_show(self):
        # Pallet's pit: Let's Go's water is alpha-tested, so what lies under it shows through its holes. The cut bed left the void (black walls, no floor).
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 5], [[0.0] * 8])
        bed = os.path.join(folder, 'bed.glb')
        hr.write_walk(bed, [((2, 0), 'grass01_com')], {}, [], [[-2.0] * 8], 1)
        water = water_scene(folder, [2, 3], -0.5)
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, bed, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        floor = os.path.join(folder, 't_bed.glb')
        self.assertTrue(os.path.exists(floor), "a pond with a cut bed gets a bed of its own")
        ys = {round(v[1], 2) for _, tri, _ in hr.triangles_uv(floor) for v in tri}
        self.assertEqual(ys, {-0.8}, "flat, 0.3 under the water at -0.5: where the bank faces end (SHORE_DOWN), so no slit stands between a bank's foot and the bed")

    def test_the_bed_is_only_under_water_cells_and_in_the_banks_own_material_never_grass(self):
        # Pallet's pond (owner: grass floor under the water; a thin dark line at the bank's foot): the bed lay under the land row beside the pond as
        # well (W7c cells), in the shore's grass, 0.2 under the bank faces' foot.
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 5], [[0.0] * 8])
        wall = os.path.join(folder, 'wall.glb')
        soil = os.path.join(folder, 'soil.glb')
        hr.write_walk(soil, [((0, 0), 'soil05_com')], {}, [], [[0.0] * 8], 1)
        wet_rules.write_bank(wall, [((1.5, -0.5), (1.5, 0.5), 0.0, 0.0, -0.8, (1, 0))], soil, 'soil05_com')
        bed = os.path.join(folder, 'bed.glb')
        hr.write_walk(bed, [((2, 0), 'grass01_com'), ((1, 0), 'grass01_com')], {}, [], [[-2.0] * 8], 1)
        water = water_scene(folder, [2, 3], -0.5)
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, wall, bed, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
        floor = os.path.join(folder, 't_bed.glb')
        xs = [v[0] for _, tri, _ in hr.triangles_uv(floor) for v in tri]
        self.assertTrue(xs)
        self.assertGreaterEqual(min(xs), 1.5 - 1e-6, "no bed under the land cell beside the pond")
        self.assertEqual({m.split('|')[0] for m, _, _ in hr.triangles_uv(floor)}, {'soil05_com'}, "the bank's own material, not the shore's grass")

    def _bed_material_with_walls(self, walls):
        """The material of the bed (`<map>_bed.glb`) of a pond '..WWW.' whose scene holds `walls`: [(material, number of faces)]."""
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 5], [[0.0] * 8])
        files = [dry]
        for i, (mat, n) in enumerate(walls):
            src = os.path.join(folder, 'src%d.glb' % i)
            hr.write_walk(src, [((0, 0), mat)], {}, [], [[0.0] * 8], 1)
            wall = os.path.join(folder, 'wall%d.glb' % i)
            wet_rules.write_bank(wall, [((1.5, -0.5 + 0.1 * k), (1.5, -0.4 + 0.1 * k), 0.0, 0.0, -0.8, (1, 0)) for k in range(n)], src, mat)
            files.append(wall)
        bed = os.path.join(folder, 'bed.glb')
        hr.write_walk(bed, [((2, 0), 'grass01_com')], {}, [], [[-2.0] * 8], 1)
        water = water_scene(folder, [2, 3], -0.5)
        files += [bed, water]
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in files])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
        return {m.split('|')[0] for m, _, _ in hr.triangles_uv(os.path.join(folder, 't_bed.glb'))}

    def test_the_bed_under_water_wears_ground_cliff_soil_sand_or_rock_never_a_props_picture(self):
        # BUG-18d92d0a (water-bed-ground): Route 19's bed wore a signboard (the commonest steep material on the map), Route 12 and 13's a bridge, Route 14 and 18's a
        # fence, Celadon's and Fuchsia's a tile, Seafoam B3F's a cave ceiling: bank_material took the commonest steep material and nothing kept props out.
        for prop in ('bm_signboard03_2_area02_3', 'roadbrige01_area08', 'roadfence01_com', 'tile02_area06', 'tenjo_01_r020d01_01'):
            self.assertEqual(self._bed_material_with_walls([(prop, 3), ('cliff01_com_grass01_com', 1)]), {'cliff01_com_grass01_com'}, prop)
        # with only a prop's picture to read the bed takes the nearest land's ground
        self.assertEqual(self._bed_material_with_walls([('bm_signboard03_2_area02_3', 3)]), {'grass01_com'})
        # and with a cliff alone nothing changes
        self.assertEqual(self._bed_material_with_walls([('cliff01_com_grass01_com', 1)]), {'cliff01_com_grass01_com'})

    def test_with_no_steep_material_to_read_the_bed_takes_the_nearest_lands_ground_never_its_tiles(self):
        # Celadon's bed wore `tile02_area06` too: the nearest land cell beside a pond cell is paving there.
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = os.path.join(folder, 'ground.glb')
        hr.write_walk(dry, [((0, 0), 'grass01_com'), ((1, 0), 'tile02_area06'), ((5, 0), 'grass01_com')], {}, [], [[0.0] * 8], 1)
        bed = os.path.join(folder, 'bed.glb')
        hr.write_walk(bed, [((2, 0), 'grass01_com')], {}, [], [[-2.0] * 8], 1)
        water = water_scene(folder, [2, 3], -0.5)
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, bed, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
        mats = {m.split('|')[0] for m, _, _ in hr.triangles_uv(os.path.join(folder, 't_bed.glb'))}
        self.assertEqual(mats, {'grass01_com'})

    def test_the_games_sheet_is_cut_to_the_water_cells_of_a_kept_pond_nothing_of_it_over_the_land_beside(self):
        # The strip across Pallet's pond: Let's Go's sheet overran the pond by a strip over the land beside it (row 16), so water showed on both sides of the
        # bank face. The sheet covers cells 1..3 here (cell 1 is land), the pond is cells 2..4: nothing of the sheet is left over the land cell 1.
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 5], [[0.0] * 8])
        bed = os.path.join(folder, 'bed.glb')
        hr.write_walk(bed, [((2, 0), 'grass01_com')], {}, [], [[-2.0] * 8], 1)
        water = water_scene(folder, [1, 2, 3], -0.5)
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, bed, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        xs = [p[0] for _, tri, _ in hr.triangles_uv(water) for p in tri]
        self.assertTrue(xs, "the sheet over the pond's own cells stays")
        self.assertGreaterEqual(min(xs), 1.5 - 1e-6, "no water over the land cell beside the pond")
        self.assertLessEqual(max(xs), 3.5 + 1e-6)

    def test_ground_over_the_water_on_a_cell_the_sheet_covers_is_cut_in_a_pond_with_added_water(self):
        # v3 (count 2, Pallet cells (9,19) and (10,19)): the sheet covers cells 2 and 3, the added quad is cell 4. A ground triangle over the
        # land cell 1 reaches over cells 2 and 3 at 0, 0.5 over the water: the bed cut made those cells wet, so the triangle was cut at their
        # edges, and its pieces over the cells the sheet covers stayed (only the quads' cells took the ground over the level off). A pond with
        # water drawn beside the sheet has nothing but water over its cells: the pieces go, the piece over the land stays.
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 5], [[0.0] * 8])
        over = water_scene(folder, [1], 0.0, material='grass01_com', extras=None, east=3.4)
        os.replace(over, os.path.join(folder, 'over.glb'))
        over = os.path.join(folder, 'over.glb')
        water = water_scene(folder, [2, 3], -0.5)
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, over, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        xs = [p[0] for tri in hr.triangles_uv(over) for p in tri[1]]
        self.assertTrue(xs, "the piece over the land cell stays")
        self.assertLessEqual(max(xs), 1.5 + 1e-6, "nothing of the ground stands over cells 2 and 3, the water's")

    def test_a_map_draws_no_water_inside_a_connected_maps_rectangle(self):
        # BUG-c3924eae (v3, count 1): Pallet's sheet ran on past its south edge over Route 21 North's own water: two surfaces on one point
        # (a dark block with a moire). The sheet is cut at the edge of the connected map's rectangle; the connected map draws its own.
        folder = tempfile.mkdtemp()
        tiles = ['.WW']
        fm = dict(fm_of(tiles), connections=[dict(direction='right', offset=0, map='n')])
        maps = dict(t=fm, n=dict(id='n', tiles=['WW'], connections=[]))
        dry = ground_scene(folder, [0], [[0.0] * 8])
        water = water_scene(folder, [1, 3, 4], -0.5)      # cells 3 and 4 lie past the edge, on the connected map's cells
        json.dump(dict(res=1, width=3, height=1, grid=[[0.0] * 3], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm, log=lambda s: None, maps=maps))
        xs = [p[0] for tri in hr.triangles_uv(water) for p in tri[1]]
        self.assertTrue(xs and min(xs) < 1.5, "the map's own cell keeps the sheet")
        self.assertLessEqual(max(xs), 2.5 + 1e-6, "nothing of the sheet stands on the connected map's cells")

    def test_a_land_edge_beside_a_water_cell_gets_a_face_down_to_under_the_water(self):
        # BUG-c3924eae (v3, count 4): Pallet's east bank stood at 0 over the water at -0.5 with no face between them, and the earth floor
        # showed. A vertical quad in the map's own bank material runs on the shared line from the ground's edge to 0.3 under the water,
        # looking toward the water (here +x land cell 0, water cell 1: the face looks along +x).
        folder = tempfile.mkdtemp()
        tiles = ['.WW']
        dry = ground_scene(folder, [0], [[0.0] * 8])
        g = gf2glb.GLB()
        mi = g.material('block04_area02', None, False, True, color=(0.5, 0.4, 0.3, 1.0), extras=None)
        # the wall only gives the face its material: it stands well inside the land (x -0.3), not as a side of the land's own at the shared line x 0.5 (that edge would get no face)
        pos = [(-0.3, -1.0, -0.5), (-0.3, -1.0, 0.5), (-0.3, 0.0, 0.5), (-0.3, 0.0, -0.5)]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(1.0, 0.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(0.0, 0.0)] * 4, 'VEC2')),
                    indices=g.acc([0, 1, 2, 0, 2, 3], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='wall', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        wall = os.path.join(folder, 'wall.glb')
        g.save(wall)
        water = water_scene(folder, [1], -0.5)
        json.dump(dict(res=1, width=3, height=1, grid=[[0.0] * 3], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, wall, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        bank = os.path.join(folder, 't_bank.glb')
        self.assertTrue(os.path.exists(bank), "the bank's face is a file of the map's scenes")
        tris = hr.triangles_uv(bank)
        self.assertEqual(len(tris), 2)
        ys = [p[1] for tri in tris for p in tri[1]]
        self.assertAlmostEqual(max(ys), 0.0, delta=0.01)
        self.assertAlmostEqual(min(ys), -0.8, delta=0.01, msg="0.3 under the water at -0.5")
        self.assertTrue(all(abs(p[0] - 0.5) < 1e-6 for tri in tris for p in tri[1]), "on the line the cells share")
        for tri in tris:       # the normal looks toward the water, +x
            a_, b_, c_ = tri[1]
            nx = (b_[1] - a_[1]) * (c_[2] - a_[2]) - (b_[2] - a_[2]) * (c_[1] - a_[1])
            self.assertGreater(nx, 0, "land is at -x, water at +x: the face looks along +x")
        names = [os.path.basename(e['path']) for e in json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes']]
        self.assertIn('t_bank.glb', names)

    def test_a_sliver_of_a_shared_mesh_that_w3_leaves_over_the_maps_own_water_is_cut(self):
        # BUG-c3924eae (v3, count 2): a mesh two nodes draw is cut by the middle of each triangle; the one whose middle lay past the edge stayed whole
        # through the water cut, and W3 then cut it at the edge and left its part over the map's own water cells (13 triangles on Pallet).
        folder = tempfile.mkdtemp()
        tiles = ['.WW']
        fm = dict(fm_of(tiles), connections=[dict(direction='right', offset=0, map='n')])
        maps = dict(t=fm, n=dict(id='n', tiles=['WW'], connections=[]))
        dry = ground_scene(folder, [0], [[0.0] * 8])
        g = gf2glb.GLB()
        mi = g.material('grass01_com', None, False, True, color=(0.3, 0.6, 0.3, 1.0), extras=None)
        pos = [(1.2, 0.0, -0.5), (3.8, 0.0, -0.5), (3.8, 0.0, 0.5), (1.2, 0.0, 0.5)]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(0.0, 0.0)] * 4, 'VEC2')),
                    indices=g.acc([0, 2, 1, 0, 3, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'] += [dict(name='a', mesh=0), dict(name='b', mesh=0, translation=[0.0, 0.0, 10.0])]
        g.j['scenes'][0]['nodes'] += [0, 1]
        over = os.path.join(folder, 'over.glb')
        g.save(over)
        water = water_scene(folder, [1, 3, 4], -0.5)      # cell 2 is FireRed water the sheet does not cover: a quad is added
        json.dump(dict(res=1, width=3, height=1, grid=[[0.0] * 3], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, over, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm, log=lambda s: None, maps=maps))
        mine = [tri for tri in hr.triangles_uv(over) if tri[1][0][2] < 5]
        self.assertEqual(mine, [], "no ground of the shared mesh stands 0.5 over the map's water cells (1 and 2)")

    def test_the_sheets_fade_stays_at_the_shore_and_the_interior_carries_the_open_water_alpha(self):
        # BUG-c3924eae (v3, count 3): Let's Go's sheet fades 0.9 -> 0.5 along its edge; in the middle of FireRed's water (and where it meets a
        # connected map's water) that fade is a seam beside the quads drawn at 0.9. The fade stays only in the shore half of a shore cell.
        folder = tempfile.mkdtemp()
        tiles = ['.....', '.WWW.', '.WWW.', '.WWW.', '.....']
        g = gf2glb.GLB()
        mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=SHADER)
        pos = [(0.6, -0.5, 2.0), (2.0, -0.5, 2.0), (3.4, -0.5, 0.6), (3.4, -0.5, 3.4)]
        col = [(1.0, 1.0, 1.0, 0.5), (1.0, 1.0, 1.0, 0.5), (1.0, 1.0, 1.0, 0.9), (1.0, 1.0, 1.0, 0.9)]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 4, 'VEC3'),
                                    TEXCOORD_0=g.acc([(0.0, 0.0)] * 4, 'VEC2'), COLOR_0=g.acc(col, 'VEC4')),
                    indices=g.acc([0, 1, 2, 0, 2, 3], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='sheet', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        sheet = os.path.join(folder, 'sheet.glb')
        g.save(sheet)
        self.assertEqual(wet_rules.lift_fade(sheet, tiles, set()), 1, "one vertex: the middle of the water")
        j, b = glb_merge.read(sheet)
        a = j['accessors'][j['meshes'][0]['primitives'][0]['attributes']['COLOR_0']]
        v = j['bufferViews'][a['bufferView']]
        import struct as st
        alphas = [st.unpack_from('<f', b, v.get('byteOffset', 0) + a.get('byteOffset', 0) + k * 16 + 12)[0] for k in range(4)]
        self.assertAlmostEqual(alphas[0], 0.5, places=4, msg="the shore half keeps its fade")
        self.assertAlmostEqual(alphas[1], 0.9, places=4, msg="the interior carries the open-water value")

    def fade_alphas(self, folder, name, pos, alphas, tiles, beyond):
        g = gf2glb.GLB()
        mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=SHADER)
        n = len(pos)
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * n, 'VEC3'),
                                    TEXCOORD_0=g.acc([(0.0, 0.0)] * n, 'VEC2'), COLOR_0=g.acc([(1.0, 1.0, 1.0, a) for a in alphas], 'VEC4')),
                    indices=g.acc([0, 1, 2] if n == 3 else [0, 1, 2, 0, 2, 3], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='sheet', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        path = os.path.join(folder, name)
        g.save(path)
        wet_rules.lift_fade(path, tiles, beyond)
        import struct as st
        j, b = glb_merge.read(path)
        a = j['accessors'][j['meshes'][0]['primitives'][0]['attributes']['COLOR_0']]
        v = j['bufferViews'][a['bufferView']]
        return [round(st.unpack_from('<f', b, v.get('byteOffset', 0) + a.get('byteOffset', 0) + k * 16 + 12)[0], 3) for k in range(n)]

    def test_a_sheet_edge_that_meets_a_connected_maps_water_carries_the_open_water_alpha_on_both_sides(self):
        # BUG-c3924eae (v3, count 3): the cut at the neighbour's rectangle leaves the sheet's faded edge at the map's own edge, where the water goes
        # on into the connected map: that edge carries the open-water value (0.9), not the fade (0.5), on the south map's north edge and the north
        # map's south edge alike. Where nothing connected is water (a shore past the edge), the fade stays.
        folder = tempfile.mkdtemp()
        north = ['.....', '.WWW.', '.WWW.']            # its south edge is z = 2.5, the water goes on into the map below
        south = ['.WWW.', '.WWW.', '.....']            # its north edge is z = -0.5
        quad_n = [(1.5, -0.5, 2.5), (2.0, -0.5, 2.5), (2.0, -0.5, 1.5), (1.5, -0.5, 1.5)]
        quad_s = [(1.5, -0.5, -0.5), (2.0, -0.5, -0.5), (2.0, -0.5, 0.5), (1.5, -0.5, 0.5)]
        edge = [0.5, 0.5, 0.9, 0.9]
        self.assertEqual(self.fade_alphas(folder, 'n1.glb', quad_n, edge, north, {(1, 3), (2, 3), (3, 3)}), [0.9, 0.9, 0.9, 0.9], "north map: its south edge meets water")
        self.assertEqual(self.fade_alphas(folder, 's1.glb', quad_s, edge, south, {(1, -1), (2, -1), (3, -1)}), [0.9, 0.9, 0.9, 0.9], "south map: its north edge meets water")
        self.assertEqual(self.fade_alphas(folder, 'n2.glb', quad_n, edge, north, set()), [0.5, 0.5, 0.9, 0.9], "no connected water: the fade stays")

    def fade_map(self, tiles, pos, alphas, fm=None, maps=None, idx=(0, 1, 2, 0, 2, 3)):
        """apply() on a map whose sheet already covers its water (the step adds none), the sheet's vertex alphas as given; returns the alphas after."""
        folder = tempfile.mkdtemp()
        w, h = len(tiles[0]), len(tiles)
        dry = ground_scene(folder, [0], [[0.0] * (w + 1) for _ in range(h + 1)])
        sheet = os.path.join(folder, 'sheet.glb')
        g = gf2glb.GLB()
        mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=SHADER)
        n = len(pos)
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * n, 'VEC3'),
                                    TEXCOORD_0=g.acc([(0.0, 0.0)] * n, 'VEC2'), COLOR_0=g.acc([(1.0, 1.0, 1.0, a) for a in alphas], 'VEC4')),
                    indices=g.acc(list(idx), 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='sheet', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        g.save(sheet)
        json.dump(dict(res=1, width=w, height=h, grid=[[0.0] * (w + 1) for _ in range(h + 1)], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(q)) for q in (dry, sheet)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm or fm_of(tiles), log=lambda s: None, maps=maps)
        import struct as st
        j, b = glb_merge.read(sheet)
        a = j['accessors'][j['meshes'][0]['primitives'][0]['attributes']['COLOR_0']]
        v = j['bufferViews'][a['bufferView']]
        return [round(st.unpack_from('<f', b, v.get('byteOffset', 0) + a.get('byteOffset', 0) + k * 16 + 12)[0], 3) for k in range(n)]

    def test_the_fade_is_lifted_on_a_map_where_the_step_adds_no_water(self):
        # water-dress: an inner pond only (no sea, no water or bed to add): Let's Go's fade stays in the shore half of a shore cell and the
        # interior carries the open-water value. The call used to sit behind "the step added water or a bed".
        tiles = ['.....', '.WWW.', '.WWW.', '.WWW.', '.....']
        # one sheet over the whole pond (cells 1-3), its centre faded 0.5 as is its corner (0.5, 0.5) in the shore half
        pos = [(2.0, -0.5, 2.0), (0.5, -0.5, 0.5), (3.5, -0.5, 0.5), (3.5, -0.5, 3.5), (0.5, -0.5, 3.5)]
        idx = (0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 1)
        self.assertEqual(self.fade_map(tiles, pos, [0.5, 0.5, 0.9, 0.9, 0.9], idx=idx), [0.9, 0.5, 0.9, 0.9, 0.9], "the interior is 0.9, the shore half keeps 0.5")

    def test_the_fade_at_a_sheet_edge_that_meets_a_connected_maps_water_is_lifted_with_nothing_else_to_do(self):
        tiles = ['.....', '.WWW.', '.WWW.']
        fm = dict(fm_of(tiles), connections=[dict(direction='down', offset=0, map='s')])
        maps = dict(t=fm, s=dict(id='s', tiles=['.WWW.', '.WWW.', '.....'], connections=[]))
        # one sheet over the pond (cells 1-3, rows 1-2); the vertex (2.0, 2.5) on its south edge is faded 0.5
        pos = [(2.0, -0.5, 1.5), (0.5, -0.5, 0.5), (3.5, -0.5, 0.5), (3.5, -0.5, 2.5), (2.0, -0.5, 2.5), (0.5, -0.5, 2.5)]
        idx = (0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5, 0, 5, 1)
        alphas = [0.9, 0.9, 0.9, 0.5, 0.5, 0.5]
        self.assertEqual(self.fade_map(tiles, pos, alphas, fm, maps, idx)[4], 0.9, "the edge meets the connected map's water: the open-water value")
        self.assertEqual(self.fade_map(tiles, pos, alphas, None, None, idx)[4], 0.5, "no connected water there: the fade stays")

    def test_the_water_this_step_adds_takes_the_vertex_colour_of_the_water_beside_it(self):
        # BUG-c3924eae (W7a): Let's Go's pond sheet carries COLOR_0 (1, 1, 1, 0.898) on every vertex; the quads drawn beside it had none and drew dark.
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 5], [[0.0] * 8])
        water = water_scene(folder, [2, 3], -0.5, color=(1.0, 1.0, 1.0, 0.898))
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        j, b = glb_merge.read(os.path.join(folder, 't_water.glb'))
        prim = j['meshes'][0]['primitives'][0]
        self.assertIn('COLOR_0', prim['attributes'], "the added water has the sheet's vertex colour")
        self.assertEqual(wet_rules.source_color(water, 'sea_com'), (1.0, 1.0, 1.0, 0.898))

    def _whole_run(self, tiles, scenes, res=2):
        """Runs apply on a temp folder; -> (folder, [sheet files], added file or None)."""
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [i for i, ch in enumerate(tiles[0]) if ch != 'W'], [[0.0] * (len(tiles[0]) * res)] * res)
        sheets = scenes(folder)
        json.dump(dict(res=res, width=len(tiles[0]), height=1, grid=[[0.0] * (len(tiles[0]) * res)] * res, ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in [dry] + sheets])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
        added = os.path.join(folder, 't_water.glb')
        return folder, sheets, (added if os.path.exists(added) else None)

    def _xs(self, path, cell):
        """(min x, max x) of the water triangle parts lying over the cell's own columns, by the triangles' corners that touch it."""
        xs = [v[0] for mat, tri, _ in hr.triangles_uv(path) if mat.startswith('sea_com') for v in tri]
        return (min(xs), max(xs)) if xs else None

    def test_the_added_water_takes_its_cell_whole_and_the_sheet_is_cut_off_it(self):
        # Replaces test_the_added_water_stops_where_the_sheet_beside_it_already_covers_the_cell, which pinned plan()'s `trim` (the box a cell's quad was shrunk
        # to). The trim no longer exists: shrinking the quad left a bare strip or two sheets whenever the sheet's edge was not on the sample line. One sheet per
        # cell now: the quad is the whole cell and Let's Go's sheet is cut off it at the cell's edge.
        folder, sheets, added = self._whole_run(['..WWW.'], lambda f: [water_scene(f, [2, 3], -0.5, east=3.1)])
        self.assertIsNotNone(added)
        self.assertNotIn('trim', wet_rules.plan(fm_of(['..WWW.']), [ground_scene(tempfile.mkdtemp(), [0, 1, 5], [[0.0] * 12] * 2), sheets[0]], [[0.0] * 12] * 2, 2))
        self.assertAlmostEqual(self._xs(added, (3, 0))[0], 2.5, places=3)
        self.assertAlmostEqual(water_cover([added], (4, 0)), 1.0, delta=0.0001, msg="cell 4 (no sheet) keeps its whole quad")
        self.assertLessEqual(self._xs(sheets[0], (3, 0))[1], 2.5 + 1e-4, "the sheet is cut off cell 3")
        self.assertAlmostEqual(water_cover([sheets[0], added], (3, 0)), 1.0, delta=0.0001)

    def test_a_slanted_sheet_edge_leaves_neither_a_bare_part_nor_two_sheets(self):
        def scenes(f):
            path = os.path.join(f, 'slant.glb')
            g = gf2glb.GLB()
            mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=SHADER)
            pos = [(1.5, -0.5, -0.5), (2.5, -0.5, -0.5), (2.5, -0.5, 0.5), (1.5, -0.5, 0.5), (2.5, -0.5, -0.5), (3.3, -0.5, -0.5), (2.5, -0.5, 0.3)]
            idx = [0, 2, 1, 0, 3, 2, 4, 6, 5]
            prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 7, 'VEC3'), TEXCOORD_0=g.acc([(0.25 * p[0], 0.25 * p[2]) for p in pos], 'VEC2')),
                        indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
            g.j['meshes'].append(dict(primitives=[prim]))
            g.j['nodes'].append(dict(name='water', mesh=0))
            g.j['scenes'][0]['nodes'].append(0)
            g.save(path)
            return [path]
        folder, sheets, added = self._whole_run(['..WWW.'], scenes)
        self.assertIsNotNone(added)
        self.assertAlmostEqual(water_cover(sheets + [added], (3, 0)), 1.0, delta=0.0001)
        self.assertAlmostEqual(water_cover(sheets, (3, 0)), 0.0, delta=0.0001, msg="the sheet has no part left on the cell the quad takes")

    def test_a_cell_the_sheet_all_but_covers_is_added_whole_though_every_sample_sees_water(self):
        folder, sheets, added = self._whole_run(['..WWW.'], lambda f: [water_scene(f, [2, 3], -0.5, east=3.45)])
        self.assertIsNotNone(added)
        self.assertAlmostEqual(self._xs(added, (3, 0))[0], 2.5, places=3)
        self.assertLessEqual(self._xs(sheets[0], (3, 0))[1], 2.5 + 1e-4)
        self.assertAlmostEqual(water_cover(sheets + [added], (3, 0)), 1.0, delta=0.0001)

    def test_a_cell_the_water_covers_whole_keeps_it_and_two_files_that_tile_a_cell_count_as_whole(self):
        folder, sheets, added = self._whole_run(['..WWW.'], lambda f: [water_scene(f, [2, 3, 4], -0.5)])
        self.assertIsNone(added, "a sheet over every cell whole: no quad")
        self.assertAlmostEqual(self._xs(sheets[0], (3, 0))[0], 1.5, places=3)
        self.assertAlmostEqual(self._xs(sheets[0], (3, 0))[1], 4.5, places=3)

        def tile(f):
            out = []
            for name, x0, x1 in (('a.glb', 1.5, 2.9), ('b.glb', 2.9, 4.5)):
                path = os.path.join(f, name)
                g = gf2glb.GLB()
                mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=SHADER)
                pos = [(x0, -0.5, -0.5), (x1, -0.5, -0.5), (x1, -0.5, 0.5), (x0, -0.5, 0.5)]
                prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(0.25 * p[0], 0.25 * p[2]) for p in pos], 'VEC2')),
                            indices=g.acc([0, 2, 1, 0, 3, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
                g.j['meshes'].append(dict(primitives=[prim]))
                g.j['nodes'].append(dict(name='water', mesh=0))
                g.j['scenes'][0]['nodes'].append(0)
                g.save(path)
                out.append(path)
            return out
        folder, sheets, added = self._whole_run(['..WWW.'], tile)
        self.assertIsNone(added, "two files that tile the cells exactly count as whole: no quad")
        self.assertAlmostEqual(self._xs(sheets[0], (3, 0))[1], 2.9, places=3, msg="neither file is cut")

    def test_a_sheet_that_starts_past_the_sample_line_leaves_no_bare_strip_beside_the_added_water(self):
        # The canal mouth on Route 21 North (water-join): the added water ends at the sample line and Let's Go's sheet starts 0.09 past it: the bed showed in
        # a strip 0.09 wide, bank to bank. After the step every point of every water cell has exactly one sheet over it.
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 5], [[0.0] * 12] * 2)
        water = water_scene(folder, [2, 3], -0.5, east=2.9)
        json.dump(dict(res=2, width=6, height=1, grid=[[0.0] * 12] * 2, ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        added = os.path.join(folder, 't_water.glb')
        self.assertTrue(os.path.exists(added))
        sheets = [water, added]
        for cell in ((2, 0), (3, 0), (4, 0)):
            self.assertAlmostEqual(water_cover(sheets, cell), 1.0, delta=0.0001, msg="water cell %s: no bare part and no part under two sheets" % (cell,))

    def test_a_pond_bank_wall_with_water_on_both_sides_is_cut_and_one_with_land_beside_it_stays(self):
        # BUG-c3924eae (W7d): Pallet's pond kept its bank wall standing in the water at x 8.92 (block04_area02): the line across the pond.
        folder = tempfile.mkdtemp()
        path = os.path.join(folder, 'walls.glb')
        g = gf2glb.GLB()
        mi = g.material('block04_area02', None, False, False, color=(0.5, 0.5, 0.5, 1.0), extras={})
        pos, idx = [], []
        for x in (2.0, 4.0):      # a wall across water cell 2 (water both sides), a wall on the cell's east edge with land beside it (cell 5 is land)
            base = len(pos)
            pos += [(x, -1.9, -0.3), (x, -1.9, 0.3), (x, -0.6, 0.3), (x, -0.6, -0.3)]
            idx += [base, base + 1, base + 2, base, base + 2, base + 3]
        pos += [(4.95, -1.9, -0.3), (4.95, -1.9, 0.3), (4.95, -0.6, 0.3), (4.95, -0.6, -0.3)]
        idx += [8, 9, 10, 8, 10, 11]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(1.0, 0.0, 0.0)] * len(pos), 'VEC3')),
                    indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='walls', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        g.save(path)
        deep = {(2, 0): -0.5, (3, 0): -0.5, (4, 0): -0.5}
        self.assertEqual(wet_rules.cut_submerged(path, deep), 4, "the walls in cells 2 and 4: water on both sides")
        self.assertEqual(len(hr.triangles_uv(path)), 2, "the wall at x 4.95 has cell 5 (land) beside it: it stays")

    def test_a_bank_wall_standing_a_rim_over_the_water_with_water_on_both_sides_is_cut_and_a_tall_one_stays(self):
        # BUG-c3924eae (W7d): Pallet's north bank wall tops out 0.25 over the water (-0.25 on a -0.5 sheet) with the sheet on both sides: a line of land across
        # the pond. A wall that rises a step or more over the water (a pier's side, a fence) is not a rim and stays.
        folder = tempfile.mkdtemp()
        path = os.path.join(folder, 'rim.glb')
        g = gf2glb.GLB()
        mi = g.material('block04_area02', None, False, False, color=(0.5, 0.5, 0.5, 1.0), extras={})
        pos, idx = [], []
        for x, top in ((2.0, -0.25), (3.0, 0.4)):
            base = len(pos)
            pos += [(x, -1.85, -0.3), (x, -1.85, 0.3), (x, top, 0.3), (x, top, -0.3)]
            idx += [base, base + 1, base + 2, base, base + 2, base + 3]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(1.0, 0.0, 0.0)] * len(pos), 'VEC3')),
                    indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='rim', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        g.save(path)
        deep = {(2, 0): -0.5, (3, 0): -0.5}
        self.assertEqual(wet_rules.cut_submerged(path, deep), 2, "the wall 0.25 over the water goes; the one 0.9 over it stays")
        self.assertEqual(len(hr.triangles_uv(path)), 2)

    def test_a_pond_with_no_water_cell_drawn_beside_it_keeps_its_bed(self):
        # BUG-c3924eae: only a pond that shows both looks (Let's Go's water over a bed, and a drawn cell with nothing under it) has its bed cut.
        tiles = ['..WW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 4], [[0.0] * 7])
        bed = os.path.join(folder, 'bed.glb')
        hr.write_walk(bed, [((2, 0), 'grass01_com'), ((3, 0), 'grass01_com')], {}, [], [[-2.0] * 7], 1)
        water = water_scene(folder, [2, 3], -0.5)
        got = wet_rules.plan(fm_of(tiles), [dry, bed, water], [[0.0] * 7], 1)
        self.assertEqual((got['dry'], got['deep']), (set(), {}), "Let's Go's water covers every water cell: nothing is drawn, nothing is cut")

    def test_the_cut_takes_the_ground_off_a_water_cell_and_leaves_a_boulder_standing_there_whole(self):
        # C39, BUG-85342e11: a boulder's rock material is ground by its kind outside a cave (scenery_kinds.is_ground), but a boulder stands on
        # the ground and is not it (scenery_kinds.standing_piece). 0.20.5's shore boulders lost the faces over the water and stood off the grid.
        folder = tempfile.mkdtemp()
        grid = [[0.0] * 7]
        ground = os.path.join(folder, 'ground.glb')
        boulder = os.path.join(folder, 'boulder.glb')
        hr.write_walk(ground, [((2, 0), 'grass01_com')], {}, [], grid, 1)
        hr.write_walk(boulder, [((2, 0), 'rock01_com_grass01_com')], {}, [], grid, 1)
        self.assertEqual(wet_rules.cut_ground(ground, {(2, 0): -0.5}), 2, "the ground's two triangles above the water's level are cut")
        self.assertEqual(wet_rules.cut_ground(boulder, {(2, 0): -0.5}), 0, "the boulder's are not")
        self.assertEqual(len(hr.triangles_uv(boulder)), 2)

    def test_a_ground_face_whose_middle_is_at_the_water_but_whose_top_stands_over_it_is_cut_at_the_surface(self):
        # BUG-5286d55d: Cerulean Cave 1F's greenblend01_com bank (a wall of ground rising from -1.5 to 1.0 across 0.2 of a water cell's edge) has its
        # middle at the water; the cut kept it by the middle, so 14 samples of 6 water cells showed ground over the water. The part over the
        # water's surface goes, the part under it stays.
        folder = tempfile.mkdtemp()
        g = gf2glb.GLB()
        mi = g.material('grass01_com', None, False, True, color=(0.4, 0.8, 0.3, 1.0), extras=dict(kind=1, shader='FieldGroundShader', tex=[], cloud=-1))
        pos = [(1.6, -1.3, 0.3), (2.4, -1.3, 0.3), (2.0, 1.0, 0.4)]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 3, 'VEC3'), TEXCOORD_0=g.acc([(0.0, 0.0)] * 3, 'VEC2')),
                    indices=g.acc([0, 2, 1], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='bank', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        path = os.path.join(folder, 'bank.glb')
        g.save(path)
        self.assertGreater(wet_rules.cut_ground(path, {(2, 0): -0.5}), 0)
        tris = [t for _, _, t in wet_rules.world_fit.glb_triangles(path, materials=True)]
        self.assertTrue(tris, "the part under the water stays")
        self.assertLessEqual(max(v[1] for t in tris for v in t), -0.5 + 1e-6, "nothing of the bank stands over the water")
        self.assertAlmostEqual(min(v[1] for t in tris for v in t), -1.3, places=3)
        self.assertEqual(wet_rules.cut_ground(path, {(2, 0): -0.5}), 0, "cut once, nothing more")

    def test_a_ground_face_over_a_water_cell_and_the_land_beside_it_is_cut_at_the_cells_edge(self):
        # BUG-28b42c09: by its middle alone, a face whose middle lay on the land kept its part over the water (0.20.5's Pallet: Let's Go's
        # grass and path over a quarter of FireRed's pond's east column, x 10), and one whose middle lay on the water took its part over the land.
        # One quad of ground over cells 1 and 2 (x 0.5 to 2.5), its two triangles across both; cell 2 is FireRed water at -0.5.
        folder = tempfile.mkdtemp()
        path = os.path.join(folder, 'ground.glb')
        g = gf2glb.GLB()
        mi = g.material('grass01_com', None, False, True, color=(1.0, 1.0, 1.0, 1.0))
        pos = [(0.5, 0.0, -0.5), (2.5, 0.0, -0.5), (2.5, 0.0, 0.5), (0.5, 0.0, 0.5)]
        uvs = [(0.25 * x, 0.25 * z) for x, _, z in pos]
        cols = [(1.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 1.0), (1.0, 0.0, 0.0, 1.0)]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc(uvs, 'VEC2'),
                                    COLOR_0=g.acc(cols, 'VEC4')),
                    indices=g.acc([0, 2, 1, 0, 3, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='ground', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        g.save(path)

        def drawn(x, z):
            for _, t, uv in hr.triangles_uv(path):
                (ax, _, az), (bx, _, bz), (cx, _, cz) = t
                d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
                l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
                l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
                if min(l1, l2, 1 - l1 - l2) >= 0:
                    return (l1 * uv[0][0] + l2 * uv[1][0] + (1 - l1 - l2) * uv[2][0])
            return None
        self.assertEqual(wet_rules.cut_ground(path, {(2, 0): -0.5}), 2, 'both triangles are cut')
        for x, z in ((0.6, -0.4), (1.0, 0.0), (1.4, 0.4), (1.4, -0.4), (1.49, 0.2)):
            self.assertIsNotNone(drawn(x, z), 'the land, cell 1, keeps its ground: (%s, %s)' % (x, z))
            self.assertAlmostEqual(drawn(x, z), 0.25 * x, 6, 'its pictures as they were')
        for x, z in ((1.51, 0.2), (1.6, 0.2), (2.0, 0.0), (2.4, -0.4), (2.4, 0.4)):
            self.assertIsNone(drawn(x, z), 'nothing of it over the water, cell 2: (%s, %s)' % (x, z))
        j, b, start = hr._read(path)
        p = j['meshes'][0]['primitives'][0]
        rows = wet_rules._rows(j, b, start, p['attributes']['COLOR_0'])
        self.assertTrue(any(abs(r[0] - 0.5) < 1e-6 and abs(r[1] - 0.5) < 1e-6 for r in rows), "a new corner at the cell's edge takes the colours between")
        self.assertEqual(wet_rules.cut_ground(path, {(2, 0): -0.5}), 0, 'cut once: nothing over the water is left')
        self.assertEqual(wet_rules.cut_ground(path, {(1, 0): 0.5}), 0, 'ground under the level stays whole')

    def test_where_the_cut_takes_the_ground_a_tree_with_none_left_at_its_foot_goes_and_one_on_land_and_a_boulder_stay(self):
        # BUG-85342e11: 0.20.5's Cinnabar Island, Vermilion and Route 20 kept 9 trees standing in the air over W2 water.
        import struct
        trunk = 'area02_tree2_tree_miki|stem01_com'
        rock = 'rock01_com_grass01_com|rock01_com'
        pos = [(2.0, 0.0, 0.0), (2.2, 0.0, 0.0), (2.0, 2.0, 0.0), (2.2, 0.0, 0.0), (2.2, 2.0, 0.0), (2.0, 2.0, 0.0),     # a tree on the water cell (2, 0)
               (0.0, 0.0, 0.0), (0.2, 0.0, 0.0), (0.0, 2.0, 0.0),                                                      # a tree on land, cell (0, 0)
               (1.8, 0.0, 0.2), (2.3, 0.0, 0.2), (2.0, 0.6, 0.2)]                                                      # a boulder on the water cell
        pb = b''.join(struct.pack('<3f', *v) for v in pos)
        ib = struct.pack('<9I', *range(9)) + struct.pack('<3I', 9, 10, 11)
        j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name='g', mesh=0)],
                 meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0), dict(attributes=dict(POSITION=0), indices=2, material=1)])],
                 materials=[dict(name=trunk, extras=dict(lg=dict(shader='FieldObjectShader'))), dict(name=rock, extras=dict(lg=dict(shader='FieldObjectShader')))],
                 accessors=[dict(bufferView=0, componentType=5126, count=len(pos), type='VEC3', min=[0, 0, 0], max=[2.3, 2, 0.2]),
                            dict(bufferView=1, componentType=5125, count=9, type='SCALAR'), dict(bufferView=2, componentType=5125, count=3, type='SCALAR')],
                 bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(pb)), dict(buffer=0, byteOffset=len(pb), byteLength=36),
                              dict(buffer=0, byteOffset=len(pb) + 36, byteLength=12)],
                 buffers=[dict(byteLength=len(pb) + len(ib))])
        g = standing_glb.Glb.__new__(standing_glb.Glb)
        g.j, g.bin, g.shader_of = j, bytearray(pb + ib), {}
        path = os.path.join(tempfile.mkdtemp(), 'scene.glb')
        g.save(path)
        self.assertEqual(wet_rules.take_trees(path, {(2, 0): -0.5}, lambda x, z: [0.0] if x < 2.1 else []), ([], [(2.0, 0.0)]),
                         'a tree on the water cell with ground still drawn at its foot keeps its place')
        self.assertEqual(wet_rules.take_trees(path, {(2, 0): -0.5}, lambda x, z: [-1.0]), ([(2.0, 0.0)], []),
                         "the tree whose foot is on the water cell, above its level, with no ground over the water there, goes")
        left = standing_glb.Glb(path)
        got, places, _ = left.pieces(0, standing_glb.I4)
        self.assertEqual(sorted((p['kind'], tuple(round(c, 3) for c in places[p['foot']])) for p in got), [('boulder', (1.8, 0.0, 0.2)), ('tree', (0.0, 0.0, 0.0))],
                         'the tree on land and the boulder stay')
        self.assertEqual(wet_rules.take_trees(path, {(2, 0): 0.5}, lambda x, z: []), ([], []), 'a foot under the water level stood on no ground the cut takes')

    @staticmethod
    def pieces_file(folder, at):
        """A scene of standing pieces: a tree with its foot at (at, 0), a boulder with its foot at (at - 0.2, 0.2) and a tree on (1, 0)."""
        import struct
        trunk = 'area02_tree2_tree_miki|stem01_com'
        rock = 'rock01_com_grass01_com|rock01_com'
        pos = [(at, 0.0, 0.0), (at + 0.2, 0.0, 0.0), (at, 2.0, 0.0), (at + 0.2, 0.0, 0.0), (at + 0.2, 2.0, 0.0), (at, 2.0, 0.0),
               (1.0, 0.0, 0.0), (1.2, 0.0, 0.0), (1.0, 2.0, 0.0),
               (at - 0.2, 0.0, 0.2), (at + 0.3, 0.0, 0.2), (at, 0.6, 0.2)]
        pb = b''.join(struct.pack('<3f', *v) for v in pos)
        ib = struct.pack('<9I', *range(9)) + struct.pack('<3I', 9, 10, 11)
        j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name='g', mesh=0)],
                 meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0), dict(attributes=dict(POSITION=0), indices=2, material=1)])],
                 materials=[dict(name=trunk, extras=dict(lg=dict(shader='FieldObjectShader'))), dict(name=rock, extras=dict(lg=dict(shader='FieldObjectShader')))],
                 accessors=[dict(bufferView=0, componentType=5126, count=len(pos), type='VEC3', min=[0, 0, 0], max=[at + 0.3, 2, 0.2]),
                            dict(bufferView=1, componentType=5125, count=9, type='SCALAR'), dict(bufferView=2, componentType=5125, count=3, type='SCALAR')],
                 bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(pb)), dict(buffer=0, byteOffset=len(pb), byteLength=36),
                              dict(buffer=0, byteOffset=len(pb) + 36, byteLength=12)],
                 buffers=[dict(byteLength=len(pb) + len(ib))])
        g = standing_glb.Glb.__new__(standing_glb.Glb)
        g.j, g.bin, g.shader_of = j, bytearray(pb + ib), {}
        path = os.path.join(folder, 'scene.glb')
        g.save(path)
        return path

    def test_a_connected_maps_water_cells_are_placed_in_this_maps_frame_on_every_side(self):
        # BUG-3a792f3a (W3): neighbour_ground_squares' placing, the connection's offset along the edge.
        fm = dict(fm_of(['...', '...']), connections=[dict(direction='right', offset=1, map='e'), dict(direction='up', offset=0, map='n'),
                                                      dict(direction='left', offset=0, map='w'), dict(direction='down', offset=-1, map='s'),
                                                      dict(direction='dive', offset=0, map='d')])
        maps = dict(e=dict(tiles=['W.']), n=dict(tiles=['..W', '...']), w=dict(tiles=['.W', '..']), s=dict(tiles=['.W..']), d=dict(tiles=['W']))
        self.assertEqual(wet_rules.past_water(fm, maps), {(3, 1), (2, -2), (-1, 0), (0, 2)})

    def test_past_the_edge_the_level_is_the_harbours_sea_else_the_nearest_water_of_the_map_else_none(self):
        folder = tempfile.mkdtemp()
        ground = os.path.join(folder, 'ground.glb')
        hr.write_walk(ground, [((x, 0), 'grass01_com') for x in range(5)], {}, [], [[0.0] * 8], 1)
        fm = dict(fm_of(['...']), connections=[dict(direction='right', offset=0, map='n')])
        maps = dict(n=dict(tiles=['W.']))
        self.assertEqual(wet_rules.past_levels(fm, maps, [ground], dict(water=-0.25), {(0, 0): [(-0.5, 'sea_com')]}), {(3, 0): -0.25}, "the harbour's sea")
        self.assertEqual(wet_rules.past_levels(fm, maps, [ground], {}, {(9, 0): [(-0.9, 'sea_com')], (2, 0): [(-0.5, 'sea_com')]}), {(3, 0): -0.5},
                         "the nearest sample of the map's water; cell 4 is the connected map's land and is not named")
        self.assertEqual(wet_rules.past_levels(fm, maps, [ground], {}, {}), {(3, 0): float('-inf')}, 'no water of its own: all of it is cut')
        self.assertEqual(wet_rules.cut_ground(ground, {(3, 0): 0.5}, wet_rules.PAST), 0, 'ground under the level stays')

    def test_past_the_edge_on_a_connected_maps_water_nothing_but_water_stands_above_the_maps_level(self):
        # BUG-3a792f3a (W3): Let's Go's Cinnabar Island is wider than FireRed's: 0.20.5 stood its trees, boulders, cliff and ground on
        # Route 20's open sea past Cinnabar's edge, where the W2 cut (the map's own cells) never reached.
        folder = tempfile.mkdtemp()
        tiles = ['...']
        fm = dict(fm_of(tiles), connections=[dict(direction='right', offset=0, map='n')])
        maps = dict(t=fm, n=dict(id='n', tiles=['W.'], connections=[]))
        grid = [[0.0] * 8]
        ground, things = os.path.join(folder, 'ground.glb'), os.path.join(folder, 'things.glb')
        hr.write_walk(ground, [((x, 0), 'grass01_com') for x in range(5)], {}, [], grid, 1)          # cells 3 and 4 lie past the edge
        hr.write_walk(things, [((3, 0), 'fence01_com'), ((4, 0), 'flower01_com'), ((3, 0), 'flower01_com')], {}, [], grid, 1)
        pieces = self.pieces_file(folder, 3.0)
        json.dump(dict(res=1, width=3, height=1, grid=[[0.0] * 3], ponds=[], buildings=[], water=-0.5), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/ground.glb'), dict(path='letsgo/things.glb'), dict(path='letsgo/scene.glb')])},
                  open(os.path.join(folder, 'scenery.json'), 'w'))
        height_before = open(os.path.join(folder, 't_height.json'), 'rb').read()
        self.assertFalse(wet_rules.apply(folder, 't', fm, log=lambda s: None), 'without the maps nothing past the edge is known: as before')
        self.assertTrue(wet_rules.apply(folder, 't', fm, log=lambda s: None, maps=maps))
        self.assertEqual(len(hr.triangles_uv(ground)), 8, "cell 3's ground (the connected map's water) is cut; its land (cell 4) and the map's own cells keep theirs")
        self.assertEqual(len(hr.triangles_uv(things)), 2, "the fence and the flowers on cell 3 are cut, the flowers on cell 4 stay")
        got, places, _ = standing_glb.Glb(pieces).pieces(0, standing_glb.I4)
        self.assertEqual(sorted((p['kind'], tuple(round(c, 3) for c in places[p['foot']])) for p in got), [('tree', (1.0, 0.0, 0.0))],
                         'the tree and the boulder past the edge go whole; the tree on the own land stays')
        scenes = json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes']
        self.assertEqual(scenes[0]['sha256'], __import__('hashlib').sha256(open(ground, 'rb').read()).hexdigest(), "the cut file's hash is set")
        self.assertEqual(open(os.path.join(folder, 't_height.json'), 'rb').read(), height_before, 'the height file is not touched')
        self.assertFalse(wet_rules.apply(folder, 't', fm, log=lambda s: None, maps=maps), 'run again: nothing left to cut')

    def test_the_lowest_water_a_map_draws_is_its_files_water_its_ponds_or_its_harbour_sea(self):
        # BUG-1a1549b5: Cerulean's sea (a sea_00 donor) lies at -0.5 under its town at about 9; the game's floor goes under it.
        folder, files, grid = self.made(range(3), [1], ['...'], level=-0.5)
        self.assertEqual(wet_rules.lowest_water(files, {}), -0.5, "the water file's")
        self.assertEqual(wet_rules.lowest_water(files, dict(ponds=[dict(level=-0.75, cells=[[0, 0]])])), -0.75, "a pond's level, lower")
        self.assertEqual(wet_rules.lowest_water(files, dict(water=-1.0)), -1.0, "the harbour's sea, lower")
        self.assertIsNone(wet_rules.lowest_water(files[:1], {}), 'no water at all')

    def test_the_raised_cells_ground_is_written_as_a_file_of_its_own_and_the_samples_are_set(self):
        tiles = ['.....']
        folder, files, grid = self.made(range(5), [2], tiles)
        grid[0] = [0.0, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0]
        json.dump(dict(res=1, width=5, height=1, grid=grid, ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/ground.glb'), dict(path='letsgo/water.glb')])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        scenes = json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes']
        self.assertEqual([os.path.basename(e['path']) for e in scenes], ['ground.glb', 'water.glb', 't_wet.glb'])
        self.assertEqual(json.load(open(os.path.join(folder, 't_height.json')))['grid'][0][2], 0.0, "cell 2's sample is its neighbours' level")


    def test_a_fill_whose_foot_reads_a_raised_cell_is_set_down_again_on_the_grid_as_raised(self):
        # BUG-d0c5aab6: the import seats the fills on the grid before W1 raises a walkable cell under Let's Go water, and W1 left them where they
        # were: 0.20.5's Fuchsia City had 4 fill boulders by its raised cells off the grid as written, -0.05 to +0.14 tile.
        import float_census
        import terrain
        tiles = ['.....']
        folder, files, grid = self.made(range(5), [2], tiles)
        grid[0] = [0.0, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0]
        thing = self.pieces_file(folder, 0.0)          # trees with their feet at x 0 and 1, a boulder at -0.2
        ground = lambda x, z: terrain.sample(1, grid, x, z)
        path, y = standing_glb.seat_fill(thing, (2.6, 0.0), ground, os.path.join(folder, 'seated.glb'))
        fills = os.path.join(folder, 't_fills.glb')
        glb_merge.merge([(path, [(2.6, y, 0.0)])], fills)
        json.dump(dict(res=1, width=5, height=1, grid=grid, ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/ground.glb'), dict(path='letsgo/water.glb'), dict(path='letsgo/t_fills.glb', fills=True)],
                             ground='firered')}, open(os.path.join(folder, 'scenery.json'), 'w'))      # on FireRed's ground a fill stands on the grid
        feet = lambda: float_census.read_scene(fills)[0]
        self.assertEqual(float_census.on_the_grid(feet(), ground), [], 'seated on the grid as the import had it')
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        after = json.load(open(os.path.join(folder, 't_height.json')))['grid']
        self.assertEqual(after[0][2], 0.0, 'cell 2 raised (its sample set to its neighbours level)')
        self.assertEqual(float_census.on_the_grid(feet(), lambda x, z: terrain.sample(1, after, x, z)), [],
                         'the tree at x 2.6 and the boulder at 2.4 read the raised sample: set down again on the grid as written')
        entry = json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes'][2]
        self.assertEqual(entry['sha256'], __import__('hashlib').sha256(open(fills, 'rb').read()).hexdigest(), "the fills file's hash is set")


    def test_on_a_map_that_keeps_its_own_ground_a_fill_by_a_raised_cell_stands_on_the_ground_the_step_draws(self):
        # BUG-b38add71 with BUG-d0c5aab6: on a map that keeps its own Let's Go ground the import seats a fill on the ground the game draws under
        # its foot (terrain.DrawnGround). Cell 2 is walkable under Let's Go water, its bed 0.4 down: W1 draws ground of its own there at its
        # neighbours' level, and the fill standing on the bed is set down on that ground.
        import float_census
        import terrain
        tiles = ['.....']
        folder = tempfile.mkdtemp()
        bed = [[0.0, 0.0, -0.4, 0.0, 0.0, 0.0, 0.0]]
        files = [ground_scene(folder, range(5), bed), water_scene(folder, [2], 0.5)]
        grid = [row[:] for row in bed]
        thing = self.pieces_file(folder, 0.0)          # trees with their feet at x 0 and 1, a boulder at -0.2
        drawn = terrain.DrawnGround(terrain.up_ground(files[:1]), 1, grid)
        path, y = standing_glb.seat_fill(thing, (2.3, 0.0), drawn.at, os.path.join(folder, 'seated.glb'))
        fills = os.path.join(folder, 't_fills.glb')
        glb_merge.merge([(path, [(2.3, y, 0.0)])], fills)
        json.dump(dict(res=1, width=5, height=1, grid=grid, ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/ground.glb'), dict(path='letsgo/water.glb'), dict(path='letsgo/t_fills.glb', fills=True)])},
                  open(os.path.join(folder, 'scenery.json'), 'w'))
        feet = lambda: float_census.read_scene(fills)[0]
        self.assertEqual(float_census.on_the_grid(feet(), drawn.at), [], "seated on the model's ground, the bed")
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        after = json.load(open(os.path.join(folder, 't_height.json')))['grid']
        now = terrain.DrawnGround(terrain.up_ground([files[0], os.path.join(folder, 't_wet.glb')]), 1, after)
        moved = [p for p in float_census.on_the_grid(feet(), drawn.at)]
        self.assertEqual(float_census.on_the_grid(feet(), now.at), [], "every foot on the ground the game draws now: W1's over the bed")
        self.assertEqual(len(moved), 2, 'the tree and the boulder over cell 2 moved; the tree over cell 3 did not')

    def foam_file(self, folder, quads, name='foam.glb', material='wave_com', y=-0.47):
        """A foam file the way Let's Go's is: quads (x0, x1, z0, z1) at -0.47 in a material of the wave kind."""
        g = gf2glb.GLB()
        foam = dict(kind=6, shader='FieldWaterShader02', tex=[], cloud=-1)
        mi = g.material(material, None, False, True, color=(1, 1, 1, 1.0), extras=foam)
        pos, uvs, idx = [], [], []
        for x0, x1, z0, z1 in quads:
            base = len(pos)
            for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1)):
                pos.append((x, y, z))
                uvs.append((x, z))
            idx += [base, base + 2, base + 1, base, base + 3, base + 2]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc(uvs, 'VEC2')),
                    indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='foam', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        path = os.path.join(folder, name)
        g.save(path)
        return path

    POND = ['.......', '.WWWWW.', '.WWWWW.', '.WWWWW.', '.......']

    def sliver_file(self, tris, material='grass01_com'):
        """A scene file of flat triangles (corners (x, y, z)) in one material, for the sliver rule."""
        folder = tempfile.mkdtemp()
        g = gf2glb.GLB()
        mi = g.material(material, None, False, True, color=(0.4, 0.7, 0.3, 1.0), extras=dict(kind=1, shader='FieldGroundShader01', tex=[], cloud=-1))
        pos = [v for t in tris for v in t]
        n = len(pos)
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * n, 'VEC3'), TEXCOORD_0=g.acc([(0.0, 0.0)] * n, 'VEC2')),
                    indices=g.acc(list(range(n)), 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='n', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        path = os.path.join(folder, 'ground.glb')
        g.save(path)
        return path

    def test_a_ground_ribbon_narrower_than_005_over_open_water_is_dropped_and_thin_pieces_that_are_not_over_open_water_stay(self):
        # Route 24 (18,39): a grass01_com triangle 0.02 wide, 9 up, hung over a water cell (a thin green ribbon in the air). Ground that thin over
        # OPEN water goes; the same thin triangle over land, a wide one over water, and a thin one in the shore half of a shore cell or across a
        # water and a land cell (a kerb, a shore edge) stay.
        tiles = ['.....', '.WWW.', '.WWW.', '.WWW.', '.....']
        ribbon = lambda x, z, w=0.02: [(x, 9.4, z), (x + 0.9, 9.4, z), (x + 0.45, 9.4, z + w)]
        wide = [(1.8, 9.4, 1.8), (2.4, 9.4, 1.8), (2.1, 9.4, 2.3)]
        cases = {
            'open water (2.0, 2.0)': (ribbon(1.55, 2.0), 1),
            'land (0, 0)': (ribbon(-0.4, 0.0), 0),
            'wide over open water': (wide, 0),
            'shore half of a shore cell (1, 1)': (ribbon(0.55, 0.6), 0),
            'across a water cell and a land cell': (ribbon(0.2, 2.0), 0),
        }
        for name, (tri, dropped) in cases.items():
            path = self.sliver_file([tri])
            self.assertEqual(wet_rules.take_slivers(path, tiles), dropped, name)
            self.assertEqual(len(hr.triangles_uv(path)), 1 - dropped, name)
        # Route 24 (18,39): the ribbon is tilted (a ramp 0.1 high over 0.25) and lies at the map's south edge, over water that goes on into the
        # connected map: it goes when `beyond` holds the cells past the edge, and stays when they are land (nothing is known to be water there)
        edge = ['.WW', '.WW', '.WW']
        tilted = [(1.52, 9.475, 2.25), (1.5, 9.435, 2.375), (1.5, 9.365, 2.5)]      # Route 24 (17.52, 9.475, 39.25) ... as the file has it
        path = self.sliver_file([tilted])
        self.assertEqual(wet_rules.take_slivers(path, edge, {(1, 3), (2, 3)}), 1, "tilted ribbon at the edge over a neighbour's water")
        path = self.sliver_file([tilted])
        self.assertEqual(wet_rules.take_slivers(path, edge, frozenset()), 0, "past the edge unknown: stays")
        # an upright thin face (a kerb or a pier's edge in a ground material: S.S. Anne's pier has 562 of them) stays over open water
        upright = [(1.55, 0.0, 2.0), (2.45, 0.0, 2.0), (2.0, 0.025, 2.0)]
        path = self.sliver_file([upright])
        self.assertEqual(wet_rules.take_slivers(path, tiles), 0, "upright: stays")
        # a thin triangle of a material that is not ground (a plank, a kerb) stays over open water
        path = self.sliver_file([ribbon(1.55, 2.0)], material='wood01_com')
        self.assertEqual(wet_rules.take_slivers(path, tiles), 0, "not ground")

    def test_apply_drops_the_ribbon_over_the_river_and_names_the_file_in_the_entry(self):
        # Route 24: the ribbon goes through apply() too (the step's other parts have nothing to do on this map), and the entry's hash is set again.
        tiles = ['.....', '.WWW.', '.WWW.', '.WWW.', '.....']
        path = self.sliver_file([[(1.55, 9.4, 2.0), (2.45, 9.4, 2.0), (2.0, 9.4, 2.02)]])
        folder = os.path.dirname(path)
        json.dump(dict(res=1, width=5, height=5, grid=[[0.0] * 6 for _ in range(6)], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/ground.glb', sha256='old')])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
        self.assertEqual(len(hr.triangles_uv(path)), 0, "the ribbon is gone")
        got = json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes'][0]['sha256']
        self.assertEqual(got, __import__('hashlib').sha256(open(path, 'rb').read()).hexdigest(), "the entry's hash is set again")

    def test_foam_at_a_map_edge_where_a_connected_map_draws_water_on_is_not_the_shore_and_goes(self):
        # Pallet's pond runs on into Route 21 North: 8 pieces of Let's Go's foam stood inside that one body at the join (the model's pond ended there).
        # Past the map's edge counts as shore only where the connected map has no water.
        tiles = ['.....', '.WWW.', '.WWW.']
        folder = tempfile.mkdtemp()
        path = self.foam_file(folder, [(2.0, 2.4, 2.1, 2.45)])        # in the south shore half of the pond's last row, at the map's edge
        kept = os.path.join(folder, 'kept.glb')
        shutil.copy(path, kept)
        self.assertEqual(wet_rules.take_foam(kept, tiles)[0], 0, "with no water past the edge the edge is a shore")
        taken, _ = wet_rules.take_foam(path, tiles, beyond={(1, 3), (2, 3), (3, 3)})
        self.assertGreater(taken, 0, "water runs on past the edge: the foam is inside the body")

    def test_wave_cut_runs_out_a_cut_wave_ends_at_the_sea_level_and_an_uncut_wave_keeps_its_rim(self):
        # ssanne-sea-sheets: a wave piece cut at a cell's quarter edge kept the donor's raised rim (0.2 up) on the new straight edge: a step standing out of the sea
        # beside the walk. The corners the cut makes come down to the sea's level; the wave not cut keeps its shape.
        folder = tempfile.mkdtemp()
        rim = -0.47 + 0.2
        path = self.foam_file(folder, [(2.0, 4.0, 0.7, 1.5),      # from the shore half out over open water: cut at z 1.0
                                       (4.2, 4.8, 0.55, 0.9)], y=rim)     # wholly in the shore half: not cut
        wet_rules.take_foam(path, self.POND, level=-0.47)
        tris = [t for _, _, t in wet_rules.world_fit.glb_triangles(path, materials=True)]
        on_cut = [v for t in tris for v in t if abs(v[2] - 1.0) < 1e-6 and v[0] < 4.1]
        self.assertTrue(on_cut, "the cut made corners on its line")
        self.assertTrue(all(abs(v[1] + 0.47) < 1e-6 for v in on_cut), [v[1] for v in on_cut])
        whole = [v for t in tris for v in t if v[0] > 4.1]
        self.assertTrue(whole and all(abs(v[1] - rim) < 1e-6 for v in whole), "a corner that is no cut's stays at its rim")

    def test_shore_foam_stays_in_the_shore_half_of_a_shore_cell_and_a_ribbon_in_open_water_is_cut_away(self):
        # BUG-1f182ae4 (W5): Pallet's pond has a ribbon of Let's Go's foam standing across it (the model's own east shore: x 8.7 to 8.9, up to
        # 0.22 over the water, in a pond FireRed runs on to x 10.5). Foam runs along a shore, in the shore half of a shore cell only.
        folder = tempfile.mkdtemp()
        path = self.foam_file(folder, [(3.0, 3.2, 0.7, 3.3),      # a ribbon across the pond, from one shore half to the other: a stub at each end
                                       (1.0, 5.0, 0.55, 0.9),     # a strip along the north shore, in its shore half
                                       (2.0, 4.0, 1.9, 2.4),      # foam lying in the middle of the pond, along nothing
                                       (0.2, 0.4, 2.0, 2.4),      # foam on a land cell: not the rule's
                                       (2.0, 2.2, 2.0, 2.0)])     # a curtain with no area over the ground: it draws nothing
        taken, area = wet_rules.take_foam(path, self.POND)
        self.assertEqual(taken, 6, "the ribbon's two triangles (it runs across the shore: the stub goes whole), the mid-pond foam's two and the curtain's two")
        self.assertGreater(area, 0.5)
        tris = [t for _, _, t in wet_rules.world_fit.glb_triangles(path, materials=True)]
        self.assertFalse([t for t in tris if all(2.9 < v[0] < 3.3 for v in t)], "no ribbon or stub left")
        self.assertEqual(sum(1 for t in tris if all(0.5 < v[2] < 0.95 and 0.9 < v[0] < 5.1 for v in t)), 2, "the strip along the shore is whole")
        self.assertEqual(sum(1 for t in tris if all(v[0] < 0.5 for v in t)), 2, "foam on a land cell is left alone")
        self.assertEqual(wet_rules.take_foam(path, self.POND)[0], 0, "run again, nothing more to take")

    def test_foam_over_the_shore_half_and_the_open_water_is_cut_at_the_quarter_cells_edge(self):
        # A strip that runs along the shore and out past its shore half (z 0.6 to 1.8, wide, not a ribbon) is cut where the shore half ends (z 1.0).
        folder = tempfile.mkdtemp()
        path = self.foam_file(folder, [(1.0, 5.0, 0.6, 1.8)])
        wet_rules.take_foam(path, self.POND)
        zs = [v[2] for _, _, t in wet_rules.world_fit.glb_triangles(path, materials=True) for v in t]
        self.assertTrue(zs and max(zs) <= 1.0 + 1e-6 and min(zs) >= 0.6 - 1e-6, "what stays lies in the shore half: z %s to %s" % (min(zs), max(zs)))

    def test_a_shore_edge_that_had_foam_and_has_none_after_gets_a_strip_along_it_in_the_models_foam(self):
        # BUG-1f182ae4 (W6): the foam the model had 0.5 to 1.5 cells off FireRed's shore is taken off (it floats in open water); the shore edge it
        # stood by gets foam of its own again: a strip along the edge on the water side, in the same material and at the same heights.
        folder = tempfile.mkdtemp()
        path = self.foam_file(folder, [(1.0, 5.0, 1.15, 1.45)])      # along the north shore, but 0.65 off it: in the middle of cell row 1
        before = wet_rules.foam_triangles([path])
        self.assertTrue(before)
        wet_rules.take_foam(path, self.POND)
        after = wet_rules.foam_triangles([path])
        self.assertEqual(after, [], "all of it was off the shore half")
        strips = wet_rules.shore_strips(self.POND, before, after)
        north = sorted(st[:4] for st in strips if st[9] == (0, 1))
        self.assertEqual(north, [(x - 0.5, 0.5, x + 0.5, 0.5) for x in (2, 3, 4, 5)], "one strip along each north shore edge that had foam (a triangle's middle) within 1.5 cells (the quad's two triangles' middles are 2.3 and 3.7), and along the next, whose nearest foam is of the same shore (sea-foam-gap)")
        self.assertTrue(all(abs(st[5] + 0.47) < 1e-6 for st in strips), "at the foam's own height over the water")
        self.assertFalse([st for st in strips if st[9] == (0, -1)], "the south shore had none near")
        # An edge whose foam is still there after W5 is not given another.
        kept = self.foam_file(tempfile.mkdtemp(), [(1.0, 5.0, 0.55, 0.9)])
        b2 = wet_rules.foam_triangles([kept])
        wet_rules.take_foam(kept, self.POND)
        self.assertEqual(wet_rules.shore_strips(self.POND, b2, wet_rules.foam_triangles([kept])), [])
        # The strips are written as a file of their own in the foam's material, facing up.
        out = os.path.join(folder, 'strips.glb')
        wet_rules.write_foam(out, strips, {})
        tris = [t for _, _, t in wet_rules.world_fit.glb_triangles(out, materials=True)]
        self.assertEqual(len(tris), 2 * len(strips))
        for (ax, ay, az), (bx, by, bz), (cx, cy, cz) in tris:
            self.assertGreater((bz - az) * (cx - ax) - (bx - ax) * (cz - az), 0, "a strip faces up")
        j = wet_rules.harbour_rules._read(out)[0]
        self.assertEqual([m['extras']['lg']['kind'] for m in j['materials']], [6], "in the model's own foam material")

    def harbour(self, quads, rock=None, level=-0.6, sheet=False):
        """A harbour map in a folder: a foam file (`quads`), and a rock standing in the sea at (x, z) when `rock`; the height file names the sea level `level`; with `sheet` a water sheet covers the whole map at it."""
        folder = tempfile.mkdtemp()
        path = self.foam_file(folder, quads)
        scenes = [dict(path='letsgo/foam.glb')]
        if rock:
            g = gf2glb.GLB()
            mi = g.material('searock01_com', None, False, True, color=(1, 1, 1, 1.0), extras=dict(kind=0, shader='FieldRockShader', tex=[], cloud=-1))
            x, z = rock
            pos = [(x - 0.2, -0.8, z), (x + 0.2, -0.8, z), (x, 0.4, z + 0.1)]
            prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 0.0, 1.0)] * 3, 'VEC3'), TEXCOORD_0=g.acc([(0, 0), (1, 0), (0, 1)], 'VEC2')),
                        indices=g.acc([0, 1, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
            g.j['meshes'].append(dict(primitives=[prim]))
            g.j['nodes'].append(dict(name='rock', mesh=0))
            g.j['scenes'][0]['nodes'].append(0)
            g.save(os.path.join(folder, 'rock.glb'))
            scenes.append(dict(path='letsgo/rock.glb'))
        if sheet:
            g = gf2glb.GLB()
            mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=SHADER)
            pos = [(-0.5, level, -0.5), (6.5, level, -0.5), (6.5, level, 4.5), (-0.5, level, 4.5)]
            prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(0, 0), (1, 0), (1, 1), (0, 1)], 'VEC2')),
                        indices=g.acc([0, 2, 1, 0, 3, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
            g.j['meshes'].append(dict(primitives=[prim]))
            g.j['nodes'].append(dict(name='sea', mesh=0))
            g.j['scenes'][0]['nodes'].append(0)
            g.save(os.path.join(folder, 'sea.glb'))
            scenes.append(dict(path='letsgo/sea.glb'))
        json.dump(dict(res=1, width=7, height=5, grid=[[0.0] * 9 for _ in range(7)], ponds=[], buildings=[], water=level), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=scenes)}, open(os.path.join(folder, 'scenery.json'), 'w'))
        return folder, path

    def test_a_harbour_map_whose_height_file_names_a_sea_level_has_its_loose_foam_cut_to_the_shore_half_like_any_other(self):
        # The six harbour maps (S.S. Anne's dock, Kindle Road, Tanoby Ruins ...) kept Let's Go's foam wherever its own shore was: the step skipped
        # them for the foam. Foam stands in the shore half of a shore cell on every map, unless a drawn thing stands in the water beside it.
        folder, path = self.harbour([(1.0, 5.0, 0.55, 0.9),      # along the north shore, in its shore half
                                     (2.0, 4.0, 1.9, 2.4)])      # in the middle of the water, along nothing
        self.assertEqual(len(wet_rules.foam_triangles([path])), 4)
        wet_rules.apply(folder, 't', fm_of(self.POND), log=lambda s: None)
        tris = [t for _, _, t in wet_rules.world_fit.glb_triangles(path, materials=True)]
        self.assertTrue(tris and all(0.5 < v[2] < 0.95 for t in tris for v in t), "only the strip along the shore is left")

    def test_a_foam_ring_round_a_rock_on_a_harbour_map_stays_where_it_is(self):
        # The dock's own test (harbour_rules.lone_foam): foam within one tile of a drawn thing in the water is a ring round it, not loose.
        folder, path = self.harbour([(2.5, 3.5, 1.9, 2.4),      # round the rock, in open water
                                     (4.0, 4.4, 1.6, 1.9)],     # loose, in open water, a tile and more from it
                                    rock=(3.0, 2.2))
        wet_rules.apply(folder, 't', fm_of(self.POND), log=lambda s: None)
        tris = [t for _, _, t in wet_rules.world_fit.glb_triangles(path, materials=True)]
        self.assertEqual(sum(1 for t in tris if all(1.8 < v[2] < 2.5 and 2.4 < v[0] < 3.6 for v in t)), 2, "the ring round the rock is whole")
        self.assertFalse([t for t in tris if all(v[0] > 3.95 for v in t)], "the loose foam in open water is gone")

    def sea_sheet(self, folder, box=(-19.0, 78.0, -46.0, 60.0), level=-0.5):
        """A harbour's sea file: one flat sea_com sheet (two triangles) over `box` (x0, x1, z0, z1), its picture running at 0.25 a tile."""
        g = gf2glb.GLB()
        mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=dict(kind=5, shader='FieldWaterShader01', tex=[], cloud=-1))
        x0, x1, z0, z1 = box
        pos = [(x0, level, z0), (x1, level, z0), (x1, level, z1), (x0, level, z1)]
        uv = [(0.25 * x, 0.25 * z) for x, _, z in pos]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc(uv, 'VEC2')),
                    indices=g.acc([0, 2, 1, 0, 3, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='sea', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        path = os.path.join(folder, 'sea.glb')
        g.save(path)
        return path

    def test_the_sea_goes_on_past_the_donors_rectangle_on_every_open_side(self):
        # BUG-bb4a0f42 (S.S. Anne's dock): the donor's sea is a rectangle that ends in a straight edge with the sky beyond.
        folder = tempfile.mkdtemp()
        sea = self.sea_sheet(folder)
        self.assertEqual(wet_rules.sea_rectangle(sea), (-19.0, 78.0, -46.0, 60.0, -0.5, 'sea_com'))
        far = os.path.join(folder, 'far.glb')
        self.assertTrue(wet_rules.write_sea_apron(far, sea, ['up', 'down', 'left', 'right']))
        tris = list(wet_rules.world_fit.glb_triangles(far, materials=True))
        self.assertEqual(len(tris), 8, "four quads, two triangles each")
        vs = [v for _, _, t in tris for v in t]
        reach = wet_rules.SEA_REACH
        self.assertEqual((min(v[0] for v in vs), max(v[0] for v in vs), min(v[2] for v in vs), max(v[2] for v in vs)), (-19.0 - reach, 78.0 + reach, -46.0 - reach, 60.0 + reach))
        self.assertTrue(all(abs(v[1] + 0.5) < 1e-6 for v in vs), "level with the sheet")
        self.assertTrue(all(mat == 'sea_com' for _, mat, _ in tris), "in the sheet's own material")
        # no overlap with the sheet and none between quads: the areas add up to the big square less the sheet
        area = sum(abs((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])) / 2 for _, _, t in tris)
        self.assertAlmostEqual(area, (97.0 + 2 * reach) * (106.0 + 2 * reach) - 97.0 * 106.0, places=0)
        # every triangle faces up
        for _, _, ((ax, _, az), (bx, _, bz), (cx, _, cz)) in tris:
            self.assertLess((bx - ax) * (cz - az) - (cx - ax) * (bz - az), 0)
        # the picture runs on at the sheet's own rate
        us = {(round(x, 3), round(z, 3)): uv for _, t, uv in wet_rules.harbour_rules.triangles_uv(far) for (x, _, z), uv in zip(t, uv)}
        self.assertEqual(us[(78.0 + reach, 60.0 + reach)], (0.25 * (78.0 + reach), 0.25 * (60.0 + reach)))

    def sea_sheet_with_hole(self, folder, hole=(3.5, 6.5, 1.5, 3.5), box=(-0.5, 9.5, -0.5, 5.5), level=-0.5):
        """A sea file whose one flat sheet is the box less a rectangular hole (x0, x1, z0, z1): four rectangles round it, two triangles each."""
        g = gf2glb.GLB()
        mi = g.material('sea_com', None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=dict(kind=5, shader='FieldWaterShader01', tex=[], cloud=-1))
        X0, X1, Z0, Z1 = box
        hx0, hx1, hz0, hz1 = hole
        rects = [(X0, X1, Z0, hz0), (X0, X1, hz1, Z1), (X0, hx0, hz0, hz1), (hx1, X1, hz0, hz1)]
        pos, idx = [], []
        for x0, x1, z0, z1 in rects:
            b = len(pos)
            pos += [(x0, level, z0), (x1, level, z0), (x1, level, z1), (x0, level, z1)]
            idx += [b, b + 2, b + 1, b, b + 3, b + 2]
        uv = [(0.25 * x, 0.25 * z) for x, _, z in pos]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc(uv, 'VEC2')),
                    indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='sea', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        path = os.path.join(folder, 'sea.glb')
        g.save(path)
        return path

    def test_water_cells_the_donors_sheet_has_a_hole_on_are_named_and_laid_with_sheet(self):
        # BUG-2bb4ca64 (S.S. Anne's dock): the donor's sheet has rectangular holes (the ship's berth, a pier of Vermilion's) over cells FireRed has water on:
        # the bed showed through the sea there, and when the ship sailed, in a long strip.
        folder = tempfile.mkdtemp()
        sea = self.sea_sheet_with_hole(folder)
        cells = [(x, z) for z in range(0, 6) for x in range(0, 10)]
        holes = wet_rules.sea_holes(sea, cells)
        self.assertEqual(holes, [(x, z) for x in (4, 5, 6) for z in (2, 3)], "the cells whose middle lies in the hole (4..6 by 2..3), nothing else")
        far = os.path.join(folder, 'far.glb')
        self.assertTrue(wet_rules.write_sea_apron(far, sea, [], fill=holes))
        tris = list(wet_rules.world_fit.glb_triangles(far, materials=True))
        self.assertEqual(len(tris), 4, "one quad a row of the hole")
        self.assertTrue(all(mat == 'sea_com' for _, mat, _ in tris) and all(abs(v[1] + 0.5) < 1e-6 for _, _, t in tris for v in t), "the sheet's own material, level with it")
        area = sum(abs((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])) / 2 for _, _, t in tris)
        self.assertAlmostEqual(area, 6.0)
        vs = [v for _, _, t in tris for v in t]
        self.assertEqual((min(v[0] for v in vs), max(v[0] for v in vs), min(v[2] for v in vs), max(v[2] for v in vs)), (3.5, 6.5, 1.5, 3.5))
        self.assertEqual(wet_rules.sea_holes(sea, [(0, 0), (9, 5)]), [], "a cell over the sheet is no hole")

    def test_the_sea_goes_on_only_past_the_open_sides(self):
        folder = tempfile.mkdtemp()
        sea = self.sea_sheet(folder)
        far = os.path.join(folder, 'far.glb')
        self.assertTrue(wet_rules.write_sea_apron(far, sea, ['down']))
        vs = [v for _, _, t in wet_rules.world_fit.glb_triangles(far, materials=True) for v in t]
        self.assertEqual((min(v[2] for v in vs), max(v[2] for v in vs)), (60.0, 60.0 + wet_rules.SEA_REACH), "south of the sheet only")
        self.assertEqual((min(v[0] for v in vs), max(v[0] for v in vs)), (-19.0, 78.0), "no wider than the sheet")
        self.assertIsNone(wet_rules.write_sea_apron(far, sea, []))


    def test_a_foam_sheet_with_one_corner_at_a_thing_and_the_rest_over_open_water_does_not_stand_there(self):
        # BUG-2bb4ca64 (S.S. Anne's dock, panels with a saw-tooth outline beside the gangway): a foam piece stayed whole when ONE corner of it was within a
        # tile of a drawn thing, so a long strip or a wide sheet of the donor's wave stood out over open water from the pier or rock it touched.
        # Only a triangle wholly beside its thing is a ring round it: the rest goes by the shore-half rule.
        folder, path = self.harbour([(3.0, 4.6, 1.9, 2.4),      # starts at the rock, runs 1.4 tiles out over open water
                                     (2.5, 3.5, 1.9, 2.4)],     # the ring round the rock
                                    rock=(3.0, 2.2))
        wet_rules.apply(folder, 't', fm_of(self.POND), log=lambda s: None)
        tris = [t for _, _, t in wet_rules.world_fit.glb_triangles(path, materials=True)]
        self.assertFalse([t for t in tris if any(v[0] > 4.0 for v in t)], "no foam stands over open water from a corner at the rock")
        self.assertEqual(sum(1 for t in tris if all(1.8 < v[2] < 2.5 and 2.4 < v[0] < 3.6 for v in t)), 2, "the ring round the rock is whole")

    def test_a_flat_foam_streak_in_open_water_on_a_harbour_map_goes_and_one_with_no_sheet_under_it_stays(self):
        # A foam piece lying at the sea's level is foam like any other: out of the shore half it goes, unless no water sheet lies under it (it is the
        # surface there, and taking it would leave a hole in the sea).
        streaks = [(1.0, 5.0, 0.55, 0.9), (3.0, 3.4, 1.7, 2.0)]      # along the north shore, and in open water
        folder, path = self.harbour(streaks, level=-0.47, sheet=True)
        wet_rules.apply(folder, 't', fm_of(self.POND), log=lambda s: None)
        tris = [t for _, _, t in wet_rules.world_fit.glb_triangles(path, materials=True)]
        self.assertTrue(tris and all(0.5 < v[2] < 0.95 for t in tris for v in t), "only the strip along the shore is left")
        folder, path = self.harbour(streaks, level=-0.47, sheet=False)
        wet_rules.apply(folder, 't', fm_of(self.POND), log=lambda s: None)
        tris = [t for _, _, t in wet_rules.world_fit.glb_triangles(path, materials=True)]
        self.assertTrue([t for t in tris if all(1.6 < v[2] < 2.1 for v in t)], "no sheet under the streak in open water: it is the surface, it stays")

    def test_a_strip_never_lies_under_the_water_of_its_cell(self):
        # BUG-0493bfb0 (Kindle Road (1,127), Trainer Tower (45,29), seen with no foam): a made Sevii map's strip took the height of the nearest foam there was, or
        # the donor's, at the sea's -2.0, while the water on its cell stood at -0.48: the strip lay under the bed and no foam showed.
        water = {(x, z): -0.48 for z, row in enumerate(self.POND) for x, c in enumerate(row) if c == 'W'}
        deep = self.foam_file(tempfile.mkdtemp(), [(1.0, 5.0, 1.15, 1.45)], y=-2.0)
        before = wet_rules.foam_triangles([deep])
        donor = before[0]
        for ponds in ((), frozenset(water)):
            strips = wet_rules.shore_strips(self.POND, before, [], ponds, donor if ponds else None, None, True, water)
            self.assertTrue(strips)
            self.assertEqual({(st[5], st[6]) for st in strips}, {(-0.46, -0.46)}, ponds and 'as ponds' or 'as sea')
        # and foam that stands on its water keeps its own height
        high = self.foam_file(tempfile.mkdtemp(), [(1.0, 5.0, 1.15, 1.45)])
        strips = wet_rules.shore_strips(self.POND, wet_rules.foam_triangles([high]), [], (), None, None, True, water)
        self.assertTrue(strips and all(abs(st[5] + 0.47) < 1e-6 for st in strips))

    def test_a_strip_is_written_in_a_foam_material_whose_name_carries_a_picture_suffix(self):
        # The foam triangles name their material as world_fit.glb_triangles does, cut at "|" (a Let's Go material is "wave_com|<picture>"); write_foam looks the
        # file's own material up by that label (the first import of the 27 maps stopped in it: StopIteration).
        folder = tempfile.mkdtemp()
        path = self.foam_file(folder, [(1.0, 5.0, 1.15, 1.45)], material='wave_com|0123abcd')
        before = wet_rules.foam_triangles([path])
        wet_rules.take_foam(path, self.POND)
        strips = wet_rules.shore_strips(self.POND, before, wet_rules.foam_triangles([path]))
        self.assertTrue(strips)
        out = os.path.join(folder, 'strips.glb')
        wet_rules.write_foam(out, strips, {})
        j = wet_rules.harbour_rules._read(out)[0]
        self.assertEqual([m['name'] for m in j['materials']], ['wave_com|0123abcd'], "the model's own material, name whole")

    def test_a_foam_strips_picture_runs_along_the_strip_and_across_it_like_letsgos_own_wave_pieces(self):
        # foam-teeth: the foam picture is one band along u. The strips took their coordinates from one flat rule over the map (rate * x, rate * z), so each metre
        # of a strip crossed the band twice (white teeth along ponds). Now u runs along the strip (0.69 a tile, one phase for collinear strips), v across
        # it from 0.15 at the shore's edge to 0.85 at the far end (the range of Let's Go's wave pieces).
        folder = tempfile.mkdtemp()
        path = self.foam_file(folder, [(1.0, 5.0, 1.15, 1.45)])
        before = wet_rules.foam_triangles([path])
        wet_rules.take_foam(path, self.POND)
        strips = wet_rules.shore_strips(self.POND, before, wet_rules.foam_triangles([path]))
        out = os.path.join(folder, 'strips.glb')
        # a hostile rate: the old rule would have used it
        wet_rules.write_foam(out, strips, {'wave_com': ((9.0, 7.0, 5.0, 3.0), path)})
        got = list(wet_rules.harbour_rules.triangles_uv(out))
        self.assertTrue(got)
        for _, tri, uv in got:
            for (x, y, z), (u, v) in zip(tri, uv):
                self.assertTrue(abs(v - 0.15) < 1e-6 or abs(v - 0.85) < 1e-6, "v across the strip: %s" % v)
                self.assertAlmostEqual(u, wet_rules.FOAM_U_PER_TILE * x, places=5, msg="the strips run along x: u is 0.69 a tile of x")
        shore = {z for _, tri, uv in got for (x, y, z), (u, v) in zip(tri, uv) if abs(v - 0.15) < 1e-6}
        far = {z for _, tri, uv in got for (x, y, z), (u, v) in zip(tri, uv) if abs(v - 0.85) < 1e-6}
        self.assertTrue(shore and far and max(shore) < min(far), "v 0.15 on the shore's edge (z 0.5), 0.85 at the water side: %s %s" % (shore, far))

    def test_foam_uv_is_one_phase_for_collinear_strips_and_follows_the_strips_own_direction(self):
        a = wet_rules.foam_uv(2.0, 0.5, (1.0, 0.0), False)
        b = wet_rules.foam_uv(3.0, 0.5, (1.0, 0.0), False)
        self.assertAlmostEqual(b[0] - a[0], wet_rules.FOAM_U_PER_TILE)
        c = wet_rules.foam_uv(3.0, 0.5, (1.0, 0.0), True)
        self.assertEqual((b[0], c[1]), (c[0], wet_rules.FOAM_V_FAR))
        d = wet_rules.foam_uv(0.5, 4.0, (0.0, 1.0), False)
        self.assertAlmostEqual(d[0], wet_rules.FOAM_U_PER_TILE * 4.0)

    def test_the_waters_top_on_each_water_cell_is_the_highest_body_the_files_draw_there_and_goes_in_the_height_file(self):
        # BUG-6d255100: Route 23's sea is drawn at 2.75 over a bed at 1.37, and RED surfing was drawn on the bed, 1.38 under it. The import
        # writes the water's top on each of FireRed's water cells (`water_top`); the game floats him on it (Scenery::afloat).
        tiles = ['.WWW.W']
        work = tempfile.mkdtemp()
        grid = [[1.37] * 6]
        files = [ground_scene(work, range(6), grid)]
        foam = dict(kind=6, shader='FieldWaterShader02', tex=[], cloud=-1)
        for name, cells, level, extras in (('sea', [1, 2], 2.75, SHADER), ('low', [2], 2.0, SHADER), ('foam', [1, 2, 3], 2.79, foam),
                                           ('edge', [5.6], 2.6, SHADER)):
            os.makedirs(os.path.join(work, name))
            files.append(water_scene(os.path.join(work, name), cells, level, extras=extras))
        self.assertEqual(wet_rules.water_tops(files, fm_of(tiles)), {(1, 0): 2.75, (2, 0): 2.75, (5, 0): 2.6},
                         "the higher of two seas; never the foam over them (cell 3 has foam alone), nor a land cell; cell 5's middle is dry, "
                         "a point a quarter in is not")
        out = tempfile.mkdtemp()
        names = ['t_%d.glb' % k for k in range(len(files))]
        for f, n in zip(files, names):
            shutil.copy(f, os.path.join(out, n))

        def manifest(scenes):
            json.dump({'t': dict(scenes=[dict(path='letsgo/' + n) for n in scenes], heights='letsgo/t_height.json')},
                      open(os.path.join(out, 'scenery.json'), 'w'))
        manifest(names)
        json.dump(dict(res=1, width=6, height=1, grid=grid), open(os.path.join(out, 't_height.json'), 'w'))
        said = []
        self.assertTrue(wet_rules.record_tops(out, 't', fm_of(tiles), log=said.append))
        held = lambda: json.load(open(os.path.join(out, 't_height.json')))
        self.assertEqual(held()['water_top'], [[1, 0, 2.75], [2, 0, 2.75], [5, 0, 2.6]])
        self.assertEqual(held()['grid'], grid, 'nothing else of the file changes')
        self.assertIn("the water's top recorded on 3 of its 4 water cell(s)", said[0])
        self.assertFalse(wet_rules.record_tops(out, 't', fm_of(tiles), log=said.append), 'run again, it changes nothing')
        manifest(names[:1])
        self.assertTrue(wet_rules.record_tops(out, 't', fm_of(tiles), log=said.append))
        self.assertNotIn('water_top', held(), 'a map whose files draw no water on its water cells has none')

    def test_nothing_but_water_stands_over_a_pond_cell_the_game_covers_a_rim_and_a_bridge_stay(self):
        # water-above / water-caves: Let's Go's cave cliff and crystal pieces (ground by their material) stood IN the cave pool's cells (cerulean_cave_1f, 140
        # triangles over six cells): the pond's cells came as `deep`/`above` only (the game draws the pond's own water, no `level_of`), and a triangle
        # wholly on such a cell was kept. A cell FireRed counts as water has nothing over its water: the piece is cut there; a rim piece on the cell
        # beside it, and a bridge (its cells are walkable to FireRed, never water cells) stay: it is the cell's FireRed class that tells a bridge from a rock.
        folder = tempfile.mkdtemp()
        grid = [[0.0] * 7]
        rock = os.path.join(folder, 'rock.glb')
        rim = os.path.join(folder, 'rim.glb')
        bridge = os.path.join(folder, 'bridge.glb')
        hr.write_walk(rock, [((2, 0), 'grass01_com')], {}, [], grid, 1)
        hr.write_walk(rim, [((1, 0), 'grass01_com')], {}, [], grid, 1)
        hr.write_walk(bridge, [((4, 0), 'grass01_com')], {}, [], grid, 1)
        pond = {(2, 0): -0.5, (3, 0): -0.5}
        self.assertEqual(wet_rules.cut_ground(rock, {}, deep=pond, above=pond, core=pond), 2, 'both triangles over the pond cell are cut')
        self.assertEqual(wet_rules.cut_ground(rock, {}, deep=pond, above=pond, core=pond), 0, 'cut once')
        self.assertEqual(wet_rules.cut_ground(rim, {}, deep=pond, above=pond, core=pond), 0, 'a rim piece on the cell beside the water stays')
        self.assertEqual(wet_rules.cut_ground(bridge, {}, deep=pond, above=pond, core=pond), 0, 'a bridge on cells that are not water cells stays')

    def test_a_land_edge_beside_water_the_game_covers_whole_still_gets_its_face(self):
        # water-edge: the step stopped when it had no water to draw and no bed to keep (Let's Go's own sheet covers every water cell), so 11 of the 30
        # maps with a land edge and no bank face (Route 13, Route 21 South, Route 4, Route 22...) never got W8's face. The face is laid there too.
        for HX, expect in ((6.5, 2), (0.5, 0)):      # a wall far off only gives the material; one on the edge's line is the face the game already draws
            self.covered_case(HX, expect)

    def covered_case(self, HX, expect):
        folder = tempfile.mkdtemp()
        tiles = ['.WW']
        dry = ground_scene(folder, [0], [[0.0] * 8])
        bed = os.path.join(folder, 'bed.glb')
        hr.write_walk(bed, [((1, 0), 'grass01_com'), ((2, 0), 'grass01_com')], {}, [], [[-2.0] * 8], 1)
        g = gf2glb.GLB()
        mi = g.material('block04_area02', None, False, True, color=(0.5, 0.4, 0.3, 1.0), extras=None)
        pos = [(HX, -1.0, -0.5), (HX, -1.0, 0.5), (HX, 0.0, 0.5), (HX, 0.0, -0.5)]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(1.0, 0.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(0.0, 0.0)] * 4, 'VEC2')),
                    indices=g.acc([0, 1, 2, 0, 2, 3], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        g.j['nodes'].append(dict(name='wall', mesh=0))
        g.j['scenes'][0]['nodes'].append(0)
        wall = os.path.join(folder, 'wall.glb')
        g.save(wall)
        water = water_scene(folder, [1, 2], -0.5)
        json.dump(dict(res=1, width=3, height=1, grid=[[0.0] * 3], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, bed, wall, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        got = wet_rules.plan(fm_of(tiles), [dry, bed, wall, water], [[0.0] * 8], 1)
        self.assertEqual((got['water'], got['deep'], got['raised']), ([], {}, []), 'nothing to draw, no bed to keep: the case that stopped the step')
        lines = []
        wet_rules.apply(folder, 't', fm_of(tiles), log=lines.append)
        bank = os.path.join(folder, 't_bank.glb')
        # one-island-bank (BUG-0493bfb0): a shore edge that gets no bank because a steep face of the files already stands there is SAID, so an import names why a map has no bank
        said = [l for l in lines if 'wet rules W8: no bank face laid' in l]
        self.assertEqual(bool(said), not expect, 'the edge is named in the log when, and only when, its face is skipped: %r' % lines)
        if expect:
            self.assertTrue(os.path.exists(bank), "the bank's face is laid under the land edge")
            self.assertEqual(len(hr.triangles_uv(bank)), expect)
        else:
            self.assertFalse(os.path.exists(bank), "an edge that already has a steep face gets no second one")

    def test_a_sheet_with_no_ground_under_it_gets_a_bed_within_three_cells_of_land_and_not_further_out(self):
        # water-bedless: a translucent sheet over no ground at all draws black; the surface shows through only near the shore (its alpha is 0.9 further out).
        # Water cells with no bed a player can see through to must be 0; open-sea cells with no bed, not seen, are left as they are.
        folder = tempfile.mkdtemp()
        tiles = ['..WWWWW']
        dry = ground_scene(folder, [0, 1], [[0.0] * 9])
        water = water_scene(folder, [2, 3, 4, 5, 6], -0.5)
        json.dump(dict(res=1, width=7, height=1, grid=[[0.0] * 9], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertEqual(sorted(wet_rules.bedless_near(fm_of(tiles), [dry, water])), [(2, 0), (3, 0), (4, 0)], 'cells 1, 2 and 3 away from land; 4 and further are open sea')
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
        bed = os.path.join(folder, 't_bed.glb')
        self.assertTrue(os.path.exists(bed), 'the bed is a file of the map')
        cells = {int(math.floor(sum(p[0] for p in tri[1]) / 3 + 0.5)) for tri in hr.triangles_uv(bed)}
        self.assertEqual(cells, {2, 3, 4})
        # ground under a cell is a bed already: no second one
        both = ground_scene(folder, [0, 1, 2, 3, 4], [[0.0] * 9])
        self.assertEqual(wet_rules.bedless_near(fm_of(tiles), [both, water]), {})

    def test_a_bank_face_looks_toward_the_water_on_all_four_sides_of_a_pond(self):
        # cerulean-cave-1f: the winding was tested on the cross product's y where its z was meant, so every face with land south of the water (dz = +1) looked
        # away from it: the far shore of a pond was no face from the water, the sky or the void showed above the sea, 61 of Cerulean Cave 1F's 168 faces.
        folder = tempfile.mkdtemp()
        soil = os.path.join(folder, 'soil.glb')
        hr.write_walk(soil, [((0, 0), 'soil05_com')], {}, [], [[0.0] * 8], 1)
        for (dx, dz), (a, c) in {(1, 0): ((1.5, -0.5), (1.5, 0.5)), (-1, 0): ((1.5, -0.5), (1.5, 0.5)), (0, 1): ((-0.5, 1.5), (0.5, 1.5)), (0, -1): ((-0.5, 1.5), (0.5, 1.5))}.items():
            for swap in (False, True):
                wall = os.path.join(folder, 'wall.glb')
                wet_rules.write_bank(wall, [((c if swap else a), (a if swap else c), 0.0, 0.0, -0.8, (dx, dz))], soil, 'soil05_com')
                for _, tri, _ in hr.triangles_uv(wall):
                    p, q, r = tri
                    e1 = [q[k] - p[k] for k in range(3)]
                    e2 = [r[k] - p[k] for k in range(3)]
                    n = (e1[1] * e2[2] - e1[2] * e2[1], e1[0] * e2[1] - e1[1] * e2[0])      # the normal's x and z
                    self.assertGreater(n[0] * -dx + n[1] * -dz, 0, 'land at (%d, %d) from the water: the face looks toward the water (swap %s)' % (dx, dz, swap))

    def test_a_blocked_cell_beside_the_pond_that_the_models_water_covers_and_no_ground_does_is_the_ponds_rim(self):
        # cerulean-cave-1f: Let's Go's cave pool runs a cell wider than FireRed's water cells, over a pit with no ground; the sheet there was cut with the
        # rest of the sheet over cells that are not water and the cell became a black hole. Only a cell the sheet covers and no ground does is the rim.
        folder = tempfile.mkdtemp()
        tiles = ['..XWWW']
        dry = ground_scene(folder, [0, 1], [[0.0] * 8])
        water = water_scene(folder, [2, 3, 4], -0.5)
        self.assertEqual(wet_rules.pool_rim(fm_of(tiles), [dry, water]), {(2, 0): -0.5})
        land = ground_scene(folder, [0, 1, 2], [[0.0] * 8])
        self.assertEqual(wet_rules.pool_rim(fm_of(tiles), [land, water]), {}, 'ground under the sheet: that is land beside the pond (Pallet), not a pit')
        self.assertEqual(wet_rules.pool_rim(fm_of(['..XXWW']), [dry, water]), {(3, 0): -0.5}, 'only the cell beside a water cell is the rim, not the one behind it')

    def test_the_rim_keeps_the_models_sheet_and_gets_a_bed_while_a_sheet_over_land_beside_the_pond_is_still_cut(self):
        folder = tempfile.mkdtemp()
        tiles = ['.XWWW']
        dry = ground_scene(folder, [0], [[0.0] * 7])
        water = water_scene(folder, [1, 2, 3], -0.5)
        json.dump(dict(res=1, width=5, height=1, grid=[[0.0] * 7], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
        cells = lambda path: {int(math.floor(sum(p[0] for p in tri[1]) / 3 + 0.5)) for tri in hr.triangles_uv(path)}
        sheet = {int(math.floor(sum(v[0] for v in t) / 3 + 0.5)) for p in (water, os.path.join(folder, 't_water.glb')) if os.path.exists(p) for t in wet_rules._body_triangles(p)}
        self.assertIn(1, sheet, 'the pit beside the pond is under water, not open to the sky')
        bed = os.path.join(folder, 't_bed.glb')
        self.assertTrue(os.path.exists(bed))
        self.assertIn(1, cells(bed), 'and it has a bed')
        # the same sheet over a cell with ground is cut: land beside the pond has no water on it
        folder2 = tempfile.mkdtemp()
        dry2 = ground_scene(folder2, [0, 1], [[0.0] * 7])
        water2 = water_scene(folder2, [1, 2, 3], -0.5)
        json.dump(dict(res=1, width=5, height=1, grid=[[0.0] * 7], ponds=[], buildings=[]), open(os.path.join(folder2, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry2, water2)])}, open(os.path.join(folder2, 'scenery.json'), 'w'))
        wet_rules.apply(folder2, 't', fm_of(tiles), log=lambda s: None)
        left = {int(math.floor(sum(v[0] for v in t) / 3 + 0.5)) for t in wet_rules._body_triangles(water2)}
        self.assertNotIn(1, left)

    def test_things_on_water_cells_trees_hedges_and_boulders_are_taken_bridges_ships_roofs_walls_and_fences_stay_by_kind(self):
        # water-things: only a standing piece (a tree, a hedge, a boulder) whose foot is on a water cell with no ground drawn over the sheet is taken. What stands OVER
        # water by design stays, by its kind: a new kind is a decision, not an accident (1.0.0's top models over water cells).
        for name in ('roadbrige01_area08', 'shipbody_ev0440', 'shipbody2_ev0440', 'obj01_area09', 'roof01_area04', 'wall01_02_area04', 'fence01_01_area04'):
            self.assertIsNone(scenery_kinds.standing_piece(name), name + ' stays')
        for name, kind in (('area02_tree2_tree_miki', 'tree'), ('tree002_newsha', 'tree')):
            self.assertEqual(scenery_kinds.standing_piece(name), kind)
        self.assertEqual(wet_rules.WATER_THINGS, ('tree', 'hedge', 'boulder'))
        folder = tempfile.mkdtemp()
        path = self.pieces_file(folder, 3.0)      # a tree at x 3, a boulder at (2.8, 0.2), a tree at x 1
        feet, _ = wet_rules.take_trees(path, {(3, 0): -0.5, (2, 0): -0.5}, lambda x, z: [], kinds=wet_rules.WATER_THINGS)
        self.assertIn((3.0, 0.0), feet, 'the tree on the water cell goes')
        self.assertTrue(any(abs(f[0] - 2.8) < 0.01 for f in feet), 'the boulder on a water cell goes too')

    def test_the_sheets_overrun_two_cells_out_is_cut_too(self):
        # Pallet and Route 21 North on the last import: the sheet also lay over land cells two cells from the pond ((5, 15), (6, 15)...), not only the cell
        # beside it. Nothing of the game's sheet is left over any land cell near a kept pond.
        tiles = ['...WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 2, 6], [[0.0] * 9])
        bed = os.path.join(folder, 'bed.glb')
        hr.write_walk(bed, [((3, 0), 'grass01_com')], {}, [], [[-2.0] * 9], 1)
        water = water_scene(folder, [1, 2, 3, 4], -0.5)
        json.dump(dict(res=1, width=7, height=1, grid=[[0.0] * 9], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, bed, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        self.assertTrue(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None))
        xs = [p[0] for _, tri, _ in hr.triangles_uv(water) for p in tri]
        self.assertTrue(xs, "the sheet over the pond's own cells stays")
        self.assertGreaterEqual(min(xs), 2.5 - 1e-6, "no water over the land cells 1 and 2")

    def test_a_face_that_ends_above_the_bed_is_carried_down_to_it_so_no_gap_stands_between(self):
        # SLIT on Route 21 North: the game's own cliff pieces in a pond end above the flat bed (0.3 under the water): a dark gap. The cell's bed is raised to the foot.
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 5], [[0.0] * 8])
        wall = os.path.join(folder, 'wall.glb')
        soil = os.path.join(folder, 'soil.glb')
        hr.write_walk(soil, [((0, 0), 'soil05_com')], {}, [], [[0.0] * 8], 1)
        wet_rules.write_bank(wall, [((1.47, -0.5), (1.47, 0.5), 0.0, 0.0, -0.6, (1, 0))], soil, 'soil05_com')
        bed = os.path.join(folder, 'bed.glb')
        hr.write_walk(bed, [((2, 0), 'grass01_com'), ((3, 0), 'grass01_com')], {}, [], [[-2.0] * 8], 1)
        water = water_scene(folder, [2, 3], -0.5)
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, wall, bed, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
        floor = os.path.join(folder, 't_bed.glb')
        low = {}
        for _, tri, _ in hr.triangles_uv(floor):
            cx = round(sum(v[0] for v in tri) / 3)
            low[cx] = min(low.get(cx, 9), min(v[1] for v in tri))
        # design-banks section 2 f (12-22): one bed height a water body; the bed never comes up, the made face goes on from the model wall's foot down to it
        self.assertAlmostEqual(low[2], -0.8, places=2)
        self.assertAlmostEqual(low[3], -0.8, places=2)
        under = [[v[1] for v in tri] for _, tri, _ in hr.triangles_uv(os.path.join(folder, 't_bank.glb')) if all(abs(v[0] - 1.5) < 1e-3 for v in tri)]
        self.assertEqual({round(y, 2) for ys in under for y in ys}, {-0.8, -0.6}, "from the wall's foot down to the bed")

    def test_pallets_real_north_bank_face_and_its_bed_meet_at_the_foot(self):
        # The face stands inside the land cell (x 1.47: a face exactly on the cell's edge, 1.5, reads as standing on the water cell and the above-water rule cuts it). Pallet's real numbers: face -0.80..+0.17, water -0.50, bed -0.80 (the face ends 0.67 over the water): the game's own cliff pieces in a pond end above the flat bed (0.3 under the water): a dark gap. The cell's bed is raised to the foot.
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 5], [[0.0] * 8])
        wall = os.path.join(folder, 'wall.glb')
        soil = os.path.join(folder, 'soil.glb')
        hr.write_walk(soil, [((0, 0), 'soil05_com')], {}, [], [[0.0] * 8], 1)
        wet_rules.write_bank(wall, [((1.47, -0.5), (1.47, 0.5), 0.17, 0.17, -0.8, (1, 0))], soil, 'soil05_com')
        bed = os.path.join(folder, 'bed.glb')
        hr.write_walk(bed, [((2, 0), 'grass01_com'), ((3, 0), 'grass01_com')], {}, [], [[-2.0] * 8], 1)
        water = water_scene(folder, [2, 3], -0.5)
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, wall, bed, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
        floor = os.path.join(folder, 't_bed.glb')
        low = {}
        for _, tri, _ in hr.triangles_uv(floor):
            cx = round(sum(v[0] for v in tri) / 3)
            low[cx] = min(low.get(cx, 9), min(v[1] for v in tri))
        self.assertAlmostEqual(low[2], -0.8, places=2, msg="Pallet: the bed beside the face stands at its foot")
        faces = [tri for _, tri, _ in hr.triangles_uv(wall)]
        self.assertTrue(faces, "the face is kept")
        self.assertAlmostEqual(max(v[1] for tri in faces for v in tri), 0.17, places=2, msg="and not cut down to the water")
        self.assertAlmostEqual(low[3], -0.8, places=2, msg="a cell with no such face keeps the flat bed")

    def test_a_rock_named_for_the_sea_is_not_the_water_so_the_bed_is_laid_under_the_real_water_and_meets_the_banks_foot(self):
        # SLIT on Route 21 North: seven cells held a sea rock (searock02, Let's Go's own, kind 0) standing on the floor at -2.0 under the sheet at -0.5. plan()
        # read the rock by its name as water, so the cell's water level was -2.0 and the bed lay 0.3 under that, 1.5 under the bank faces' foot.
        tiles = ['..WWW.']
        folder = tempfile.mkdtemp()
        dry = ground_scene(folder, [0, 1, 5], [[0.0] * 8])
        sheet_dir, rock_dir = tempfile.mkdtemp(), tempfile.mkdtemp()
        sheet = water_scene(sheet_dir, [3, 4], -0.5)
        rock = water_scene(rock_dir, [4], -2.0, material='searock02_com', extras=dict(kind=0))
        sheet_to, rock_to = os.path.join(folder, 'sheet.glb'), os.path.join(folder, 'rock.glb')
        shutil.copy(sheet, sheet_to)
        shutil.copy(rock, rock_to)
        got = wet_rules.plan(fm_of(tiles), [dry, sheet_to, rock_to], [[0.0] * 8], 1)
        self.assertEqual(got['deep'].get((4, 0)), -0.5, "the water's level over the rock's cell is the sheet's, not the rock's foot")
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(q)) for q in (dry, sheet_to, rock_to)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda m: None)
        low = {}
        for _, tri, _ in hr.triangles_uv(os.path.join(folder, 't_bed.glb')):
            cx = round(sum(v[0] for v in tri) / 3)
            low[cx] = min(low.get(cx, 9), min(v[1] for v in tri))
        self.assertAlmostEqual(low[4], -0.8, places=2, msg="the bed under the rock's cell lies where every other cell's does")


class DuplicateSheets(unittest.TestCase):
    """water-cover (TWO): Let's Go's own area files each lay the same sea over the same cells (Route 12's three files, Route 20's two); a cell keeps ONE sheet."""

    def two(self, levels, cells=(0, 1)):
        folder = tempfile.mkdtemp()
        files = []
        for k, level in enumerate(levels):
            os.makedirs(os.path.join(folder, str(k)))
            files.append(water_scene(os.path.join(folder, str(k)), list(cells), level))
        return files

    def levels(self, files):
        return [sorted({round(v[1], 3) for t in wet_rules._body_triangles(f) for v in t}) for f in files]

    def test_two_sheets_at_one_level_keep_the_first_file_and_the_copy_goes(self):
        files = self.two([-0.5, -0.5])
        self.assertEqual(wet_rules.drop_duplicate_sheets(files), 4)      # 2 cells x 2 triangles
        self.assertEqual(self.levels(files), [[-0.5], []])

    def test_a_sheet_at_the_maps_sea_level_stays_over_a_stray_one_above_it(self):
        files = self.two([0.38, -0.5, 0.26])
        wet_rules.drop_duplicate_sheets(files, level=-0.5)
        self.assertEqual(self.levels(files), [[], [-0.5], []])

    def test_with_none_at_the_sea_level_the_highest_stays(self):
        files = self.two([0.26, 0.38])
        wet_rules.drop_duplicate_sheets(files, level=-0.5)
        self.assertEqual(self.levels(files), [[], [0.38]])

    def test_a_sheet_over_cells_no_other_covers_is_not_touched(self):
        a, b = self.two([0.1, 0.1], cells=(0, 1))[0], None
        folder = tempfile.mkdtemp()
        only = water_scene(folder, [5], 0.1)
        self.assertEqual(wet_rules.drop_duplicate_sheets([a, only]), 0)
        self.assertEqual(self.levels([a, only]), [[0.1], [0.1]])

    def test_a_rock_named_for_the_sea_is_dropped_only_as_an_exact_copy(self):
        rock = dict(kind=0, shader='FieldObjectShader', tex=[], cloud=-1)
        folder = tempfile.mkdtemp()
        files = []
        for k, level in enumerate((-2.0, -2.0)):
            os.makedirs(os.path.join(folder, str(k)))
            path = water_scene(os.path.join(folder, str(k)), [0], level, material='searock02_com', extras=rock)
            files.append(path)
        self.assertEqual(wet_rules.drop_duplicate_sheets(files), 2)
        other = water_scene(tempfile.mkdtemp(), [3], -2.0, material='searock02_com', extras=rock)
        self.assertEqual(wet_rules.drop_duplicate_sheets([files[0], other]), 0, 'a different rock stays')

    def test_a_waves_foam_is_dropped_only_as_an_exact_copy(self):
        foam = dict(kind=6, shader='FieldWaterShader02', tex=[], cloud=-1)
        files = []
        for k in range(2):
            folder = tempfile.mkdtemp()
            files.append(water_scene(folder, [0], -0.5, material='wave_com', extras=foam))
        self.assertEqual(wet_rules.drop_duplicate_sheets(files), 2)
        other = water_scene(tempfile.mkdtemp(), [3], -0.5, material='wave_com', extras=foam)
        self.assertEqual(wet_rules.drop_duplicate_sheets([files[0], other]), 0, 'other foam stays')


class CoverCells(unittest.TestCase):
    """water-cover part two (TWO): sheets that overlap with DIFFERENT triangles (another split of the same sea, one long quad over cell quads) keep ONE sheet per
    cell: the winner by the same order as the equal copies' (the sea level, else the highest, among equals the first file); a loser's triangles are cut at the
    cells' edges and what lies over a cell the winner covers whole goes."""

    def files(self, specs):
        folder = tempfile.mkdtemp()
        out = []
        for k, (cells, level, kw) in enumerate(specs):
            os.makedirs(os.path.join(folder, str(k)))
            out.append(water_scene(os.path.join(folder, str(k)), cells, level, **kw))
        return out

    def area(self, path, x0, x1):
        """the sheet's area in the strip x0 .. x1 (z -0.5 .. 0.5), by 0.01 samples"""
        n = 0
        for t in wet_rules._body_triangles(path):
            (ax, _, az), (bx, _, bz), (cx, _, cz) = t
            d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
            if d == 0:
                continue
            for i in range(int((x1 - x0) * 100)):
                for k in range(100):
                    px, pz = x0 + (i + .5) / 100, -0.5 + (k + .5) / 100
                    l1 = ((bz - cz) * (px - cx) + (cx - bx) * (pz - cz)) / d
                    l2 = ((cz - az) * (px - cx) + (ax - cx) * (pz - cz)) / d
                    if min(l1, l2, 1 - l1 - l2) >= 0:
                        n += 1
        return n / 10000.0

    def test_two_triangulations_of_one_sea_keep_one_sheet(self):
        a, b = self.files([([0, 1, 2], -0.5, {}), ([0, 1, 2], -0.5, dict(flip=True))])
        self.assertEqual(wet_rules.drop_duplicate_sheets([a, b]), 0, 'the equal-copy pass finds no triangle the same')
        self.assertGreater(wet_rules.cover_cells([a, b], -0.5), 0)
        self.assertAlmostEqual(self.area(a, -0.5, 2.5), 3.0, delta=0.05)
        self.assertAlmostEqual(self.area(b, -0.5, 2.5), 0.0, delta=0.05)

    def test_one_long_quad_over_cell_quads_keeps_the_first_file(self):
        a, b = self.files([([0, 1, 2], -0.5, dict(one=True)), ([0, 1, 2], -0.5, {})])
        wet_rules.cover_cells([a, b], -0.5)
        self.assertAlmostEqual(self.area(a, -0.5, 2.5), 3.0, delta=0.05)
        self.assertAlmostEqual(self.area(b, -0.5, 2.5), 0.0, delta=0.05)

    def test_the_loser_keeps_the_cells_the_winner_does_not_cover(self):
        a, b = self.files([([0, 1], -0.5, {}), ([0, 1, 2, 3], -0.5, dict(flip=True))])
        wet_rules.cover_cells([a, b], -0.5)
        self.assertAlmostEqual(self.area(a, -0.5, 1.5), 2.0, delta=0.05)
        self.assertAlmostEqual(self.area(b, -0.5, 1.5), 0.0, delta=0.05)
        self.assertAlmostEqual(self.area(b, 1.5, 3.5), 2.0, delta=0.05, msg='cells 2 and 3 stay: nothing else covers them')

    def test_the_sheet_at_the_sea_level_wins_over_an_earlier_one_at_another_height(self):
        a, b = self.files([([0, 1], 0.3, {}), ([0, 1], -0.5, dict(flip=True))])
        wet_rules.cover_cells([a, b], -0.5)
        self.assertAlmostEqual(self.area(a, -0.5, 1.5), 0.0, delta=0.05)
        self.assertAlmostEqual(self.area(b, -0.5, 1.5), 2.0, delta=0.05)

    def test_a_winner_a_hair_short_of_a_cell_edge_still_wins_the_cell(self):
        a, b = self.files([([0, 1], -0.5, dict(east=1.46)), ([0, 1], -0.5, dict(flip=True))])      # a ends 0.04 short of cell 1's east edge (samples lie 1/16 in from it)
        wet_rules.cover_cells([a, b], -0.5)
        self.assertAlmostEqual(self.area(b, -0.5, 1.5), 0.0, delta=0.05)

    def test_a_cell_the_winner_covers_only_in_part_keeps_both(self):
        a, b = self.files([([0, 1], -0.5, dict(east=1.0)), ([0, 1], -0.5, dict(flip=True))])      # a ends at x 1.0, half of cell 1
        wet_rules.cover_cells([a, b], -0.5)
        self.assertAlmostEqual(self.area(b, 0.5, 1.5), 1.0, delta=0.05, msg='cell 1 is not covered whole by a: b keeps it')
        self.assertAlmostEqual(self.area(b, -0.5, 0.5), 0.0, delta=0.05)


class RecordedLevels(unittest.TestCase):
    """The rule that sets a water level records it in the map's height file (`sea_level`: the sea held at the datum; `lake_levels`: each lake the plateau rule
    lifted); the cover step reads it: a copy at a lifted lake's level is kept (water on a plateau is never the copy left underground), else the copy at the
    recorded sea level, else the most common level (and the highest, then the first file) as before."""

    def made(self, specs, **record):
        folder = tempfile.mkdtemp()
        files = []
        for k, (cells, level) in enumerate(specs):
            os.makedirs(os.path.join(folder, str(k)))
            files.append(water_scene(os.path.join(folder, str(k)), cells, level, flip=bool(k % 2)))
        return folder, files, record

    def levels(self, files):
        return [sorted({round(v[1], 3) for t in wet_rules._body_triangles(f) for v in t}) for f in files]

    def run_apply(self, specs, **record):
        folder = tempfile.mkdtemp()
        names = []
        for k, (cells, level) in enumerate(specs):
            os.makedirs(os.path.join(folder, str(k)))
            names.append(shutil.copy(water_scene(os.path.join(folder, str(k)), cells, level, flip=bool(k % 2)), os.path.join(folder, 'f%d.glb' % k)))
        tiles = ['.' + 'W' * 5]      # the last water cell has no sheet: the step has work to do
        json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[], **record), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(q)) for q in names])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        wet_rules.apply(folder, 't', fm_of(tiles), log=lambda m: None)
        return self.levels(names)

    def test_a_lifted_lake_is_kept_against_a_copy_left_underground_in_either_file_order(self):
        for order in ((8.37, -0.5), (-0.5, 8.37)):
            _, files, _ = self.made([([0, 1], order[0]), ([0, 1], order[1])])
            wet_rules.drop_duplicate_sheets(files, None, lakes=[8.37])
            wet_rules.cover_cells(files, None, lakes=[8.37])
            kept = [k for k, lv in enumerate(self.levels(files)) if lv]
            self.assertEqual([order[k] for k in kept], [8.37], order)

    def test_a_lifted_lake_is_kept_by_the_cover_step_even_when_the_copy_below_has_more_triangles(self):
        _, files, _ = self.made([([0, 1, 2, 3], -0.5), ([0, 1], 8.37)])
        wet_rules.cover_cells(files, None, lakes=[8.37])
        self.assertEqual(self.levels(files)[1], [8.37])
        self.assertEqual(wet_rules.cover_cells([], None, lakes=[8.37]), 0)

    def test_the_recorded_sea_level_keeps_its_copy_though_a_stray_higher_one_has_more_triangles(self):
        got = self.run_apply([([1, 2, 3, 4], 0.26), ([1, 2], -0.5)], sea_level=-0.5)
        self.assertEqual(got[1], [-0.5], 'the sea-level sheet is kept over its cells')
        self.assertEqual(got[0], [0.26], 'the stray keeps the cells nothing else covers')

    def test_the_height_files_lake_level_is_read_by_apply(self):
        got = self.run_apply([([1, 2], -0.5), ([1, 2], 8.37)], lake_levels=[8.37])
        self.assertEqual(got, [[], [8.37]])

    def test_with_nothing_recorded_the_most_common_level_decides_as_before(self):
        got = self.run_apply([([1, 2, 3, 4], 0.26), ([1, 2], -0.5)])
        self.assertEqual(got[1], [], 'the plurality level (0.26) wins, nothing recorded')


class OneLevelPerBody(unittest.TestCase):
    """BUG-18d92d0a part 4/5: water that goes on across a border is ONE body; a body on high ground has one level (Route 4's pool held at the datum under 8.7 of
    ground, Cerulean 8.378, Route 24 8.392 and 8.453), a body that is the sea keeps the datum (Route 12)."""

    def maps(self):
        def m(mid, rows, conns):
            return dict(id=mid, tiles=rows, connections=conns)
        return {
            'four': m('four', ['..', '.W'], [dict(direction='right', map='ceru', offset=0)]),
            'ceru': m('ceru', ['W.', 'W.'], [dict(direction='left', map='four', offset=0), dict(direction='up', map='tf', offset=0)]),
            'tf': m('tf', ['.W', '.W'], [dict(direction='down', map='ceru', offset=0)]),
            'alone': m('alone', ['W.', '..'], []),
        }

    def test_maps_whose_water_meets_across_a_border_are_one_body(self):
        maps = self.maps()
        # four (1,1) is water and ceru's left column (0,0), (0,1) is water: four's right border row 1 meets ceru's left border row 1.
        self.assertEqual(sorted(sorted(b) for b in wet_rules.water_bodies(maps)), [['ceru', 'four']])
        maps['ceru']['tiles'] = ['WW', 'WW']      # ceru's top row (0, 0) and (1, 0) is water, tf's bottom row (1, 1) is water: tf's down border meets ceru's up
        maps['tf']['tiles'] = ['.W', '.W']
        self.assertEqual(sorted(sorted(b) for b in wet_rules.water_bodies(maps)), [['ceru', 'four', 'tf']])

    def test_a_body_on_high_ground_gets_the_lowest_of_its_lakes_whatever_held_the_datum(self):
        record = {'four': dict(sea=-0.5, lakes=[], low=8.74), 'ceru': dict(sea=None, lakes=[8.378], low=8.3), 'tf': dict(sea=None, lakes=[8.392, 8.453], low=8.3)}
        moves = wet_rules.body_moves([{'four', 'ceru', 'tf'}], record)
        self.assertEqual(moves, {'four': {-0.5: 8.378}, 'tf': {8.392: 8.378, 8.453: 8.378}})

    def test_a_body_with_a_sea_map_is_the_sea_and_nothing_moves(self):
        record = {'r12': dict(sea=-0.5, lakes=[], low=-1.2), 'r13': dict(sea=-0.5, lakes=[0.3], low=-0.9)}
        self.assertEqual(wet_rules.body_moves([{'r12', 'r13'}], record), {})

    def test_a_body_with_no_lifted_lake_is_left_alone(self):
        self.assertEqual(wet_rules.body_moves([{'a', 'b'}], {'a': dict(sea=-0.5, lakes=[], low=8.0), 'b': dict(sea=-0.5, lakes=[], low=8.0)}), {})

    def test_shift_water_moves_the_water_at_the_old_level_and_nothing_else(self):
        folder = tempfile.mkdtemp()
        low = water_scene(folder, [0, 1], -0.5, name='low.glb')
        high = shutil.copy(water_scene(folder, [0, 1], 8.2, name='high.glb'), os.path.join(folder, 'other.glb'))
        self.assertEqual(wet_rules.shift_water(low, -0.5, 8.878), 1)
        ys = lambda f: sorted({round(v[1], 3) for t in wet_rules._body_triangles(f) for v in t})
        self.assertEqual(ys(low), [8.378])
        self.assertEqual(wet_rules.shift_water(high, -0.5, 8.878), 0, 'a file whose water is not at the old level is not moved')
        self.assertEqual(ys(high), [8.2])


class BareCells(unittest.TestCase):
    """water-cover (BARE): a FireRed water cell no sheet covers gets one at the map's level."""

    def test_a_water_cell_no_sheet_covers_is_bare_and_a_covered_one_is_not(self):
        folder = tempfile.mkdtemp()
        sheet = water_scene(folder, [0, 1], -0.5)
        self.assertEqual(wet_rules.bare_cells([sheet], fm_of(['WWW'])), [(2, 0)])
        self.assertEqual(wet_rules.bare_cells([sheet], fm_of(['WWW']), skip={(2, 0)}), [], 'a cell this step already draws is not bare')
        self.assertEqual(wet_rules.bare_cells([sheet], fm_of(['WW.'])), [], 'land is not water')

    def test_a_cell_a_sheet_covers_under_half_of_is_bare(self):
        folder = tempfile.mkdtemp()
        sheet = water_scene(folder, [0, 1], -0.5, east=1.1)       # the last cell's east side pulled in to 1.1: x 0.5 .. 1.1 of a cell 0.5 .. 1.5
        self.assertEqual(wet_rules.bare_cells([sheet], fm_of(['.W'])), [], 'covered over a half')
        short = water_scene(tempfile.mkdtemp(), [0, 1], -0.5, east=0.75)
        self.assertEqual(wet_rules.bare_cells([short], fm_of(['.W'])), [(1, 0)])

    def test_apply_lays_a_quad_on_a_water_cell_the_cuts_left_with_no_sheet_at_the_sea_level(self):
        # (the cut that takes the sheet off a cell inside the map is stood in for by past_rect naming it; cell 3 is dry in Let's Go's files, so the step draws water)
        folder = tempfile.mkdtemp()
        tiles = ['.WWW']
        fm = dict(fm_of(tiles), connections=[dict(direction='right', offset=0, map='n')])
        maps = dict(t=fm, n=dict(id='n', tiles=['W'], connections=[]))
        dry = ground_scene(folder, [0, 3], [[0.0] * 8])
        water = water_scene(folder, [1, 2], -0.5)
        json.dump(dict(res=1, width=4, height=1, grid=[[0.0] * 4], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        real = wet_rules.past_rect
        wet_rules.past_rect = lambda f, m: {(2, 0)}
        try:
            self.assertTrue(wet_rules.apply(folder, 't', fm, log=lambda s: None, maps=maps))
        finally:
            wet_rules.past_rect = real
        added = os.path.join(folder, 't_water.glb')
        tris = wet_rules._body_triangles(added)
        xs = sorted({round(sum(v[0] for v in t) / 3) for t in tris})
        self.assertIn(2, xs, 'a quad on the cell the cut left bare')
        self.assertEqual({round(v[1], 3) for t in tris for v in t}, {-0.5}, 'at the sea level')

    def test_a_bank_face_takes_its_picture_the_way_the_lands_own_sides_do_and_in_the_banks_material(self):
        # The land's own sides are mapped top-down (u = x / 3, v = -z / 3: every height the same streak of the earth); the face was mapped
        # (0.5 x, 0.5 y) and showed another part of the picture: Pallet's slate-blue wall, the zigzag.
        folder = tempfile.mkdtemp()
        soil = os.path.join(folder, 'soil.glb')
        hr.write_walk(soil, [((0, 0), 'soil05_com')], {}, [], [[0.0] * 8], 1)
        wall = os.path.join(folder, 'wall.glb')
        wet_rules.write_bank(wall, [((6.5, 16.0), (6.5, 17.0), 0.0, 0.1, -0.8, (1, 0))], soil, 'soil05_com')
        tris = hr.triangles_uv(wall)
        self.assertEqual({m.split('|')[0] for m, _, _ in tris}, {'soil05_com'})
        for _, tri, uv in tris:
            for (x, y, z), (u, v) in zip(tri, uv):
                self.assertAlmostEqual(u, x / 3.0, places=5)
                self.assertAlmostEqual(v, -z / 3.0, places=5, msg="no height in the picture's v")

if __name__ == '__main__':
    unittest.main()


class BedRow(unittest.TestCase):
    def test_the_setup_row_names_the_eight_maps_whose_1_1_0_bed_wore_a_prop(self):
        # measured with wet_rules.bed_wears over the materials of every made <map>_bed.glb of the 1.1.0 install
        row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                          'water-bed-wears-ground-never-a-prop.json'), encoding='utf-8'))
        self.assertEqual(row['areas'], ['celadon', 'fuchsia', 'route12', 'route13', 'route14', 'route18', 'route19', 'seafoam_islands_b3f'])
        self.assertEqual(row['at'], '1.2.0')


def test_a_sand_face_half_over_the_water_is_cut_at_the_cells_edge(tmp_path):
    # route21-sand-wedges: flat sand lying over a land cell and a water cell was kept whole (sand is no ground kind): a wedge out over the sea.
    path = os.path.join(str(tmp_path), 'sand.glb')
    hr.write_walk(path, [((x, 0), 'sand01_com') for x in (0, 1, 2)], {}, [], [[0.0] * 5] * 3, 1)
    n = wet_rules.cut_ground(path, {(1, 0): -1.0})
    assert n > 0, 'the sand over the water cell goes'
    assert wet_rules.GROUND('sand01_com') and not wet_rules.GROUND('searock01_com')
