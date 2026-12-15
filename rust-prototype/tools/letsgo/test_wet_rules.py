"""The wet rules (wet_rules.py) on a small made map and made scenes, no game files."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb_merge  # noqa: E402
import gf2glb  # noqa: E402
import harbour_rules as hr  # noqa: E402
import wet_rules  # noqa: E402

SHADER = dict(kind=5, shader='FieldOceanShader07', tex=[], cloud=-1)


def fm_of(rows):
    return dict(id='t', tiles=rows, cells=[0] * (len(rows) * len(rows[0])), map_type='MAP_TYPE_CITY')


def ground_scene(folder, cells, grid):
    path = os.path.join(folder, 'ground.glb')
    hr.write_walk(path, [((x, 0), 'grass01_com') for x in cells], {}, [], grid, 1)
    return path


def water_scene(folder, cells, level, material='sea_com', extras=SHADER):
    """A water file the way Let's Go's is: one quad per cell at `level`, a material with the water kind's extras."""
    path = os.path.join(folder, 'water.glb')
    g = gf2glb.GLB()
    mi = g.material(material, None, False, True, color=(0.35, 0.5, 0.95, 1.0), extras=extras)
    pos, uvs, idx = [], [], []
    for cx in cells:
        base = len(pos)
        for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)):
            pos.append((cx + dx, level, dz))
            uvs.append((0.25 * (cx + dx), 0.25 * dz))
        idx += [base, base + 2, base + 1, base, base + 3, base + 2]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc(uvs, 'VEC2')),
                indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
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
        self.assertEqual(got['raised'], [])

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
        self.assertEqual([os.path.basename(e['path']) for e in scenes], ['ground.glb', 'water.glb', 't_water.glb'])
        j, _ = glb_merge.read(os.path.join(folder, 't_water.glb'))
        self.assertEqual(j['materials'][0]['name'], 'sea_com')
        self.assertEqual(j['materials'][0]['extras']['lg']['shader'], 'FieldOceanShader07')
        self.assertEqual((j['accessors'][0]['min'], j['accessors'][0]['max']), ([1.5, -0.5, -0.5], [2.5, -0.5, 0.5]), "one quad on cell 2 at the water's level")
        self.assertEqual(len(hr.triangles_uv(files[0])), before - 2, "the two triangles of cell 2's ground are cut")
        self.assertEqual(json.load(open(os.path.join(folder, 't_height.json')))['ponds'], [], "the flat sheet is off the cell the water covers")
        self.assertEqual(scenes[0]['sha256'], __import__('hashlib').sha256(open(files[0], 'rb').read()).hexdigest(), "the cut file's hash is set")
        self.assertFalse(wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None), "the step ran: the entries name the files")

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


if __name__ == '__main__':
    unittest.main()
