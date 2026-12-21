"""route4-ground: the picture the game gives a FireRed cell is one table (ground_pictures.json) that presentation.rs::path_weight reads too; the pins are the
two readers' meeting point (presentation.rs::the_path_weights_are_the_importers_table checks the same pins)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ground_pictures as gp  # noqa: E402


def test_every_pin_of_the_table_is_the_weight_python_computes():
    assert len(gp.TABLE['pins']) >= 5
    for p in gp.TABLE['pins']:
        assert abs(gp.path_weight(p['tiles'], p['x'], p['z']) - p['weight']) < 1e-3, p


def test_a_path_cell_and_its_surround_are_soil_and_the_grass_beyond_is_none():
    tiles = ['.....', '..p..', '.....']
    assert gp.path_weight(tiles, 2, 1) == 1.0
    assert 0.0 < gp.path_weight(tiles, 2.6, 1.0) < 1.0, 'the soil fades over the path cell\'s edge'
    assert gp.path_weight(tiles, 4, 1) == 0.0 and gp.path_weight(tiles, 0, 0) == 0.0
