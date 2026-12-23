"""route4-ground: the picture the game gives a FireRed cell is one table (ground_pictures.json) that presentation.rs::path_weight reads too; the pins are the
two readers' meeting point (presentation.rs::the_path_weights_are_the_importers_table checks the same pins)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gate_opening
import ground_cut
import gate_opening  # noqa: E402
import ground_cut  # noqa: E402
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


def test_a_town_with_holes_and_no_soil_weight_in_any_model_takes_firereds_word():
    """The map run stopped at lavender (12-22 14:50): no model of the map said a soil weight, so hole_soil_rows gave None, dirt_rows passed it on and
    said_rows read it. The three steps as import_map chains them."""
    res = 2
    holes = [[True, True, False, False], [False, False, False, False]]
    rows = ground_cut.hole_soil_rows(holes, [[[None] * 4 for _ in range(2)]], res, [lambda x, z: True])
    rows = gate_opening.dirt_rows(rows, [], 4, 2)
    assert rows is None
    got = gp.said_rows(rows, holes, res, lambda x, z: 1.0 if x == 0 else None)
    assert got == ['99..', '....']


def test_no_word_for_any_hole_leaves_no_rows():
    holes = [[True, False]]
    assert gp.said_rows(None, holes, 1, lambda x, z: None) is None
