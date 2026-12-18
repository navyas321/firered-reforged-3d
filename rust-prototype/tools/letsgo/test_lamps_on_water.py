"""BUG-18d92d0a step 7 (BUG-f333e5d0): a lamp post whose base stands on a water cell FireRed draws water on is taken away whole, like one on a
cell one walks on (Vermilion's two lamps at (7, 10) and (8, 10) stood in the harbour). A water cell is no cell one walks on, so the cull kept it."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_area_rules import made_map, part  # noqa: E402

LAMP = ('lamp01_town006_area9_2|lamp01_town006_area9',)


def lamp_at(x, z, mats=LAMP, first=0):
    """A lamp post: base, pole and head one above the other (S-30), the head's middle a little off the base."""
    parts = [part('prop', (x, z), mats=mats, size=0.2, low=0.0), part('prop', (x, z + 0.05), mats=mats, size=0.2, low=1.0),
             part('prop', (x, z + 0.3), mats=mats, size=0.4, low=2.0)]
    for i, p in enumerate(parts):
        p['key'] = (first, i)
    return parts


def test_a_lamp_on_a_water_cell_is_taken_away_whole():
    fm = made_map(['WW', 'WX'])
    gone, kept, n = area_rules.cull(lamp_at(0.0, 0.0), fm, lambda x, z: 0.0)
    assert gone == {(0, 0), (0, 1), (0, 2)} and kept == [] and n == 1, (gone, kept)


def test_a_lamp_on_land_beside_the_water_stays():
    fm = made_map(['W.X', 'WXX'])
    gone, kept, n = area_rules.cull(lamp_at(2.0, 0.0), fm, lambda x, z: 0.0)       # a cell FireRed blocks: it stays as before
    assert gone == set() and len(kept) == 1 and n == 0


def test_a_prop_that_is_no_lamp_on_a_water_cell_stays():
    # a pier's post and a boat's fittings stand over water cells (harbour_rules): only a lamp post is taken
    fm = made_map(['WW', 'WX'])
    gone, kept, n = area_rules.cull(lamp_at(0.0, 0.0, mats=('pier01_town006|pier01',)), fm, lambda x, z: 0.0)
    assert gone == set() and len(kept) == 1 and n == 0


def test_a_lamp_whose_head_hangs_over_water_but_whose_base_is_on_land_stays_by_the_base():
    fm = made_map(['XW'])
    gone, kept, n = area_rules.cull(lamp_at(0.0, 0.0), fm, lambda x, z: 0.0)
    assert gone == set() and len(kept) == 1
