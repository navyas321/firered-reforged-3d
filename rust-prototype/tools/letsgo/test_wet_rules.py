"""The wet rules (wet_rules.py) on a small made map and made scenes, no game files."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import wet_rules  # noqa: E402


def fm_of(rows):
    return dict(id='t', tiles=rows, cells=[0] * (len(rows) * len(rows[0])), map_type='MAP_TYPE_CITY')


def scene(folder, name, cells, material, grid, levels=None):
    path = os.path.join(folder, name)
    hr.write_walk(path, [((x, 0), material) for x in cells], {}, [], grid, 1, levels=levels)
    return path


class Wet(unittest.TestCase):
    def made(self, ground, water, tiles):
        folder = tempfile.mkdtemp()
        grid = [[0.0] * (len(tiles[0]) + 2)]
        files = [scene(folder, 'ground.glb', ground, 'grass01_com', grid),
                 scene(folder, 'water.glb', water, 'sea_com', grid, levels={(x, 0): 0.5 for x in water})]
        return folder, files, grid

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

    def test_a_water_cell_with_dry_ground_is_dry_and_one_under_water_is_not(self):
        tiles = ['..WW.']
        _, files, grid = self.made(range(5), [3], tiles)
        got = wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertEqual(got['dry'], {(2, 0)}, "cell 3 has Let's Go water over it, cell 2 has ground")
        self.assertEqual(got['raised'], [])

    def test_water_with_no_ground_under_it_is_the_games_own_ground_not_this_rules(self):
        tiles = ['.....']
        _, files, grid = self.made([0, 1, 3, 4], [2], tiles)
        got = wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertEqual((got['raised'], got['dry']), ([], set()), "cell 2 has water and no ground: a hole the game fills")

    def test_walkable_cells_under_water_with_no_dry_cell_beside_them_stop_by_name(self):
        tiles = ['...']
        _, files, grid = self.made(range(3), [0, 1, 2], tiles)
        with self.assertRaises(ValueError) as e:
            wet_rules.plan(fm_of(tiles), files, grid, 1)
        self.assertIn('are under water and no cell with a ground', str(e.exception))
        self.assertIn('(0, 0)', str(e.exception))

    def test_the_step_sets_the_samples_adds_the_pond_and_names_the_file_once(self):
        folder, files, grid = self.made(range(5), [4], ['.....'])
        tiles = ['..W..']
        json.dump(dict(res=1, width=5, height=1, grid=[[0.0] * 7], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
        json.dump({'t': dict(scenes=[dict(path='letsgo/ground.glb'), dict(path='letsgo/water.glb')])}, open(os.path.join(folder, 'scenery.json'), 'w'))
        fm = fm_of(tiles)
        # cell 4 is walkable and under water; cell 2 is a water cell on dry ground
        self.assertTrue(wet_rules.apply(folder, 't', fm, log=lambda s: None))
        heights = json.load(open(os.path.join(folder, 't_height.json')))
        self.assertEqual(heights['ponds'], [dict(level=wet_rules.LIFT, cells=[[2, 0]])])
        entry = json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes'][-1]
        self.assertEqual(entry['path'], 'letsgo/t_wet.glb')
        self.assertTrue(os.path.exists(os.path.join(folder, 't_wet.glb')))
        self.assertFalse(wet_rules.apply(folder, 't', fm, log=lambda s: None), "the step ran: the entry names the file")


if __name__ == '__main__':
    unittest.main()
