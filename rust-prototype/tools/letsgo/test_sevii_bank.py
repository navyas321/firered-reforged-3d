"""BUG-0493bfb0: a Sevii island's land stands over the sea on a made cliff whose foot is at the ground (0.0), the sea 0.5 under it: bank_material took only a steep face that
reaches down to the water, so such an island had no bank material, no bank face and no bed, and its water edges stood bare (a lone grass cell on the sea, the sides of a canal)."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb_merge  # noqa: E402
import wet_rules  # noqa: E402


def quad(x0, z0, x1, z1, y):
    return [[(x0, y, z0), (x0, y, z1), (x1, y, z0)], [(x1, y, z1), (x1, y, z0), (x0, y, z1)]]


def wall(x0, z0, x1, z1, ya, yb):
    a, b, c, d = (x0, ya, z0), (x1, ya, z1), (x1, yb, z1), (x0, yb, z0)
    return [[a, b, c], [a, c, d]]


def glb(folder, name, tris_by_material):
    out = glb_merge.Out()
    prims = []
    for mat, tris in tris_by_material.items():
        pos, uv, idx = [], [], []
        for t in tris:
            base = len(pos)
            for x, y, z in t:
                pos.append((x, y, z))
                uv.append((x / 3.0, -z / 3.0))
            idx += [base, base + 1, base + 2]
        out.j['materials'].append(dict(name=mat, pbrMetallicRoughness={}))
        prims.append(dict(attributes=dict(POSITION=wet_rules._acc(out, pos, 'VEC3', 5126, 34962, True), NORMAL=wet_rules._acc(out, [(0.0, 1.0, 0.0)] * len(pos), 'VEC3', 5126, 34962),
                                          TEXCOORD_0=wet_rules._acc(out, uv, 'VEC2', 5126, 34962)),
                          indices=wet_rules._acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=len(out.j['materials']) - 1, mode=4))
    out.j['meshes'].append(dict(name='m', primitives=prims))
    out.j['nodes'].append(dict(name='n', mesh=0))
    out.j['scenes'][0]['nodes'].append(0)
    path = os.path.join(folder, name)
    out.save(path)
    return path


class SeviiBank(unittest.TestCase):
    def files(self, foot):
        folder = tempfile.mkdtemp()
        return [glb(folder, 'isle_ground.glb', {'sevii_cliff_1': wall(5.0, 0.0, 5.0, 1.0, foot, 2.0), 'sevii_floor_grass': quad(0.0, 0.0, 3.0, 3.0, 2.0)})]

    def test_a_made_cliff_that_stands_from_the_ground_down_to_half_a_tile_over_the_sea_is_the_banks_material_of_a_made_island(self):
        got = wet_rules.bank_material(self.files(0.0), -0.5, island=True)
        self.assertEqual(got and got[1], 'sevii_cliff_1', "a made island has no cliff that reaches the water: the bank wears the island's own steep material")

    def test_a_kanto_map_keeps_the_rule_as_it_was_and_a_cliff_that_reaches_the_water_is_still_the_pick(self):
        self.assertIsNone(wet_rules.bank_material(self.files(0.0), -0.5), 'a map that is no made island: unchanged')
        self.assertEqual(wet_rules.bank_material(self.files(-0.8), -0.5)[1], 'sevii_cliff_1')
        self.assertEqual(wet_rules.bank_material(self.files(-0.8), -0.5, island=True)[1], 'sevii_cliff_1')

    def test_a_map_with_no_steep_face_has_none_even_for_an_island(self):
        folder = tempfile.mkdtemp()
        flat = glb(folder, 'flat.glb', {'sevii_floor_grass': quad(0.0, 0.0, 3.0, 3.0, 2.0)})
        self.assertIsNone(wet_rules.bank_material([flat], -0.5, island=True))

    def test_the_setup_row_names_the_islands_that_gain_a_bank_in_the_1_2_1_files(self):
        # measured by applying the rule to copies of the 1.2.1 made files of every Sevii map with water (read only)
        row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                          'a-sevii-islands-shore-slopes-down-in-the-islands-rock.json'), encoding='utf-8'))
        self.assertEqual(row['at'], '1.2.2')
        self.assertEqual(row['areas'], ['birth_island_exterior', 'bond_bridge', 'cape_brink', 'five_island', 'memorial_pillar', 'navel_rock_exterior', 'sevault_canyon_entrance', 'two_island'])


class BedFloor(unittest.TestCase):
    """BUG-b2b70abb: a river's bed wore the cliff's picture (vertical stripes laid flat, a brown striped slab under the water); Let's Go's own floor under the water is flat ground."""

    def files(self, floor_y):
        folder = tempfile.mkdtemp()
        return [glb(folder, 'r_0.glb', {'cliff07_com_grass01_com': wall(5.0, 0.0, 5.0, 1.0, 0.0, 2.0) * 3, 'grass01_com_soil01_com': quad(0.0, 0.0, 3.0, 3.0, floor_y),
                                       'grass01_com_plane02': quad(6.0, 0.0, 9.0, 3.0, 2.0)})]

    def test_a_bed_wears_the_flat_ground_lets_go_draws_under_the_water_before_the_cliff(self):
        got = wet_rules.bank_material(self.files(-0.2), 0.0, bed=True)
        self.assertEqual(got and got[1], 'grass01_com_soil01_com')

    def test_a_bed_that_wears_any_other_picture_than_a_cliff_stays_as_it_is(self):
        folder = tempfile.mkdtemp()
        f = glb(folder, 'r_0.glb', {'soil05_com': wall(5.0, 0.0, 5.0, 1.0, 0.0, 2.0) * 3, 'grass01_com_soil01_com': quad(0.0, 0.0, 3.0, 3.0, -0.2)})
        self.assertEqual(wet_rules.bank_material([f], 0.0, bed=True)[1], 'soil05_com')

    def test_the_bank_still_wears_the_cliff_and_a_bed_with_no_floor_under_the_water_wears_it_too(self):
        self.assertEqual(wet_rules.bank_material(self.files(-0.2), 0.0)[1], 'cliff07_com_grass01_com')
        self.assertEqual(wet_rules.bank_material(self.files(1.5), 0.0, bed=True)[1], 'cliff07_com_grass01_com', 'the flat ground is above the water: not a floor')


    def test_the_setup_row_names_the_maps_whose_bed_wore_a_cliff_in_the_whole_imports_files(self):
        # measured by the rule itself over runs/line-1221/assets/letsgo (bank_material(bed=True) against each map's bed file), read only
        row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                          'a-river-bed-in-a-cliffs-picture-wears-the-ground-under-the-water.json'), encoding='utf-8'))
        self.assertEqual(row['at'], '1.2.2')
        self.assertEqual(row['areas'], ['cerulean', 'fuchsia', 'route10', 'route14', 'route16', 'route22', 'route24', 'route4'])


class SeviiBed(unittest.TestCase):
    """A made island's bed in sevii_cliff_* is the cliff's stripes laid flat too (BUG-b2b70abb): it wears the island's own sand, else its own rock floor."""

    def files(self, floors):
        folder = tempfile.mkdtemp()
        mats = {'sevii_cliff_1': wall(5.0, 0.0, 5.0, 1.0, 0.0, 2.0) * 3}
        for k, name in enumerate(floors):
            mats[name] = quad(0.0 + 4 * k, 0.0, 3.0 + 4 * k, 3.0, 0.0)
        return [glb(folder, 'isle_ground.glb', mats)]

    def test_a_made_islands_bed_in_a_sevii_cliff_wears_its_own_sand(self):
        self.assertEqual(wet_rules.bank_material(self.files(['sevii_floor_grass', 'sevii_floor_rock', 'sevii_floor_sand']), -0.5, bed=True, island=True)[1], 'sevii_floor_sand')

    def test_with_no_sand_it_wears_the_rock_floor_never_grass_never_the_cliff(self):
        self.assertEqual(wet_rules.bank_material(self.files(['sevii_floor_grass', 'sevii_floor_rock']), -0.5, bed=True, island=True)[1], 'sevii_floor_rock')
        self.assertEqual(wet_rules.bank_material(self.files(['sevii_floor_grass']), -0.5, bed=True, island=True)[1], 'sevii_cliff_1', 'only grass: the cliff stays, never grass')

    def test_the_bank_of_a_made_island_still_wears_the_cliff(self):
        self.assertEqual(wet_rules.bank_material(self.files(['sevii_floor_sand']), -0.5, island=True)[1], 'sevii_cliff_1')


if __name__ == '__main__':
    unittest.main()


def test_the_sea_goes_on_past_an_edge_that_holds_water_only():
    import import_letsgo_field as F
    fm = dict(tiles=['WWW', '...', 'X.X'])
    out = F.sea_beyond_edge(fm)
    assert out(1, -1) and not out(-1, 1) and not out(3, 1) and not out(1, 3), 'the north edge is water, the other three are not (one pool does not make a sea)'
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'outside=sea_beyond_edge(fm, maps)' in src
