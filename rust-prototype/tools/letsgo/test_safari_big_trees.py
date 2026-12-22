"""safari-hill-lumps-133 (BUG-18fb0872): FireRed's big Safari trees beside the paths stood as rows of lime rocks."""
import area_rules


def fm(metatile, tileset):
    return dict(tiles=['.X'], cells=[1, metatile], tilesets=['primary/general', tileset], props=[], signs=[], map_type='MAP_TYPE_ROUTE')


def test_a_big_safari_trees_cells_take_a_tree_not_a_rock():
    for metatile in (758, 766, 800, 807):      # crown, crown's side, its edge, the foot by the trunk
        assert area_rules.fill_kind(fm(metatile, 'secondary/fuchsia_city'), 1, 0) == 'tree', metatile


def test_the_same_number_elsewhere_and_a_low_bush_stay_as_before():
    assert area_rules.fill_kind(fm(758, 'secondary/cerulean_city'), 1, 0) == 'rock'
    assert area_rules.fill_kind(fm(756, 'secondary/fuchsia_city'), 1, 0) == 'rock'      # (640 + 116, the low hedge: not the big tree)
