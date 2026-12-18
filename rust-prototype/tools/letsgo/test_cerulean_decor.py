"""BUG-c2364d7b, Cerulean (decided option A): the decorative house beside the Mart (node town004_00_obj/house, 101 building parts, model box x 33.3..38.3, z 25.25..28.25)
was never drawn in 1.1.0 because the decor rule ran only on DECOR_MAPS = (celadon, saffron_connection). With cerulean in the list the house follows the Mart
(94 parts of town004_00_obj/bldg_shop, box x 28.81..33.29, z 25.26..28.29, which it touches: gap 0.01) by the Mart's move (-2.05, +0.55) and lands squeezed by at most
10% in x on FireRed's blocked cells (x 24..35, rows 26..28). The boxes are the real ones: the cluster is the house node's own parts standing at x 33..38.5, z 25..29
(building_clusters joins them into one); the carrier's move is the 1.1.0 fit's door move for the shop at (29, 28). The map is made up from the real blocked rows."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_stage2_rules import rows_map  # noqa: E402


def scene():
    tiles = ['.' * 46 for _ in range(36)]
    for z in (26, 27, 28):
        tiles[z] = '.' * 24 + 'X' * 12 + '.' * 10          # x 24..35 blocked; 36, 37 open
    fm = rows_map('cerulean', tiles)

    def part(key, box):
        return dict(key=key, kind='building', bbox=box, path='town/x', tris=[], centre=((box[0] + box[1]) / 2, (box[2] + box[3]) / 2))
    mart = [part((1, 0), (28.81, 33.29, 25.26, 28.29))]
    house = [part((2, 0), (33.3, 38.3, 25.25, 28.25))]
    carrier = dict(entry=(29, 28), boxes=[mart[0]['bbox']], cover=set(), src=(30.0, 28.5), dst=(27.95, 29.05), k=1.0, axis=(1.0, 1.0), own=True)
    return fm, mart, house, carrier


def test_the_house_beside_the_mart_follows_it_squeezed_by_at_most_10_percent_onto_blocked_cells():
    fm, mart, house, carrier = scene()
    stay, follow = area_rules.decor_houses(mart + house, fm, {(2, 0)}, {(1, 0)}, [], [carrier], set(), set())
    assert stay == set() and set(follow) == {(2, 0)}, 'not in place (column 36 is walked); it follows'
    f = follow[(2, 0)]
    assert f['squeeze'] is not None and f['squeeze'][0] == 'x' and f['squeeze'][1] >= 0.9, f
    cells = area_rules.footprint_cells(tuple(f['box']))
    assert cells and all(fm['tiles'][z][x] == 'X' for x, z in cells), 'nothing of it on a cell one walks on'


def test_cerulean_is_in_the_decor_maps_and_the_row_names_it():
    import json
    assert 'cerulean' in area_rules.DECOR_MAPS, 'the rule never ran on Cerulean at v1.1.0'
    assert 'cerulean' not in area_rules.DECOR_DEEP_MAPS, 'the deep squeezes stay Celadon\'s'
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'cerulean-house-beside-the-mart-follows-it.json'), encoding='utf-8'))
    assert row['areas'] == ['cerulean'] and row['at'] == '1.2.0'
