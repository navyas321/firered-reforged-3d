"""island-flat-bank (Water Labyrinth, found in the made files of 1.3.0): a made Sevii island that has no cliff piece at all (grass and path floors only) has no steep triangle,
so `wet_rules.bank_material` found no picture for its bank and its bed, no bank.glb and no bed.glb were written, and the land stood as a thin sheet over the sea.
An island with no steep piece takes its own flat floor for the bank and the bed: sand, else rock, else path; never grass (an island of grass alone keeps none, test_sevii_bank).
usage: python -m pytest test_island_flat_bank.py"""
import os
import sys
import tempfile

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import harbour_rules as hr  # noqa: E402
import wet_rules  # noqa: E402


def island(*materials):
    path = os.path.join(tempfile.mkdtemp(), 'ground.glb')
    hr.write_walk(path, [((i, 0), m) for i, m in enumerate(materials)], {}, [], [[0.0] * 8], 1)
    return [path]


@pytest.mark.parametrize('bed', [False, True])
def test_an_island_of_grass_and_path_floors_still_has_a_bank_and_a_bed_picture(bed):
    pick = wet_rules.bank_material(island('sevii_floor_grass', 'sevii_floor_path'), -0.5, bed=bed, island=True)
    assert pick is not None
    assert pick[1].split('|')[0] == 'sevii_floor_path'


@pytest.mark.parametrize('floors,want', [
    (('sevii_floor_grass', 'sevii_floor_path', 'sevii_floor_sand', 'sevii_floor_rock'), 'sevii_floor_sand'),
    (('sevii_floor_grass', 'sevii_floor_path', 'sevii_floor_rock'), 'sevii_floor_rock'),
])
def test_the_order_is_sand_rock_path(floors, want):
    pick = wet_rules.bank_material(island(*floors), -0.5, island=True)
    assert pick is not None and pick[1].split('|')[0] == want


def test_an_island_of_grass_alone_still_has_none():
    assert wet_rules.bank_material(island('sevii_floor_grass'), -0.5, island=True) is None


def test_a_map_that_is_not_an_island_still_has_none():
    assert wet_rules.bank_material(island('sevii_floor_grass', 'sevii_floor_path'), -0.5, island=False) is None


def test_the_bank_stands_only_on_the_line_between_a_water_cell_and_land_never_between_two_walked_cells():
    # a 4 x 3 island of grass and path floors: row 0 water, rows 1 and 2 walked land
    tiles = ['WWWW', 'GGPG', 'GGGG']
    levels = {(x, 0): -0.5 for x in range(4)}
    faces = wet_rules.bank_faces(tiles, levels, lambda x, z: [0.0] if z > 0.5 else [])
    assert len(faces) == 4
    for a, b, _, _, _, (dx, dz) in faces:
        mid_x, mid_z = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
        assert (dx, dz) == (0, 1) and mid_z == 0.5, 'only the water edge of row 1 has a face'
        assert tiles[int(mid_z + 0.5)][int(mid_x + 0.5)] != 'W'


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
