"""Rock walls on rocky ground (BUG-5e1a7bc1): made-up maps. A walk of FireRed's lies in no rock; the rock round a gate steps by whole
courses; a band cell is the flank of its own top; a wall FireRed draws stands at one height."""
import json
import math
import os

import pytest

import made_ground
from test_made_ground import FOUR_ROWS, NAVEL_ROWS, rock_zone, rows_field


def walks_clear(zone):
    """[(cell, why)]: every walk of the zone file that rock holds: half a cell of it at another height than the file's, or in the field."""
    laid = made_ground.laid(zone)
    tops, faces = made_ground.rock_field(laid)
    half = made_ground.surface(laid, {'r': 1.0})
    closed = made_ground.closed(zone)['cells']
    heights = zone.get('heights') or [[0] * len(row) for row in zone['cells']]
    falls = made_ground.flights(zone, 'waterfall')
    stairs = made_ground.flights(zone)
    out = []
    for z, row in enumerate(zone['cells']):
        for x, c in enumerate(row):
            if c in '#~ ' or (x, z) in stairs or (x, z) in falls or closed[z][x] == '#':
                continue
            if (x, z) in tops or (x, z) in faces:
                out.append(((x, z), 'in the rock field'))
            off = [half[at][0] for at in ((2 * x + i, 2 * z + j) for i in (0, 1) for j in (0, 1))
                   if at in half and abs(half[at][0] - heights[z][x] / 100) > 0.005]
            if off:
                out.append(((x, z), 'stands %s, the file says %s' % (off, heights[z][x] / 100)))
    return out


def test_no_walked_cell_of_firered_s_is_inside_rock():
    for zone in (NAVEL_ROWS, FOUR_ROWS):
        assert walks_clear(zone) == [], 'the walk lies in the rock'


WORLD = os.environ.get('FIRERED_WORLD', '')


@pytest.mark.skipif(not os.path.isdir(os.path.join(WORLD, 'zones')), reason='FIRERED_WORLD names no made world')
def test_no_walked_cell_of_any_made_place_is_inside_rock():
    for name in sorted(os.listdir(os.path.join(WORLD, 'zones'))):
        with open(os.path.join(WORLD, 'zones', name), encoding='utf-8') as f:
            zone = json.load(f)
        if zone.get('kind') in ('town', 'route') and zone.get('walls'):
            assert walks_clear(zone) == [], name


def test_rock_one_course_high_south_of_a_lawn_stays_at_one_course():
    zone = rock_zone(['.....', '.....', '#####', '.....'], [[81] * 5, [81] * 5, [181] * 5, [81] * 5])
    zone['kind'] = 'town'
    assert walks_clear(zone) == []
    tops, faces = made_ground.rock_field(made_ground.laid(zone))
    assert max(h for h in (*tops.values(), *(f[0] for f in faces.values()))) <= 1.81 + 1e-3


def banded_zone():
    """A ridge's top on the second tier at column 2 with its east band at 3, two west bands (4, 5) of the lower top at column 6."""
    cells = ['########'] * 5 + ['........']
    heights = [[281] * 4 + [181] * 4 for _ in range(5)] + [[81] * 8]
    tops = ['  T   T '] * 5 + ['        ']
    return dict(rock_zone(cells, heights, tops), band_faces=['   EWW  '] * 5 + ['        '])


def test_a_band_is_the_flank_of_its_own_top():
    zone = banded_zone()
    field = rows_field(zone)
    high = lambda x, z: field[0].get((x, z), field[1].get((x, z), (None,))[0])
    for z in range(5):
        assert high(3, z) == high(2, z), 'the east band is its west top\'s'
        assert high(4, z) == high(5, z) == high(6, z), 'the west bands are their east top\'s, ring and tie or not'
        assert high(3, z) > high(4, z), 'one step, and it lies on one x'


def test_a_band_with_no_top_at_its_row_s_end_is_counted_as_before():
    zone = banded_zone()
    zone['tops'] = ['  T     '] * 5 + ['        ']
    assert rows_field(zone) == rows_field(dict(zone, band_faces=['   E    '] * 5 + ['        '])), 'the west bands have no top: the ring as today'


def base_zone():
    """A building's floor (under (1..3, 1)) and a walk rock walls in (4, 1), FireRed's south wall (x 1..4, row 2) with the lawn at its foot,
    and a higher top at the shut walk's corner."""
    cells = ['########', '####.###', '########', '........', '........']
    heights = [[281] * 8] + [[81] * 8 for _ in range(4)]
    tops = ['     T  '] + ['        '] * 4
    zone = rock_zone(cells, heights, tops)
    return dict(zone, south_faces=['        '] * 2 + [' UUUU   '] + ['        '] * 2,
                doors=[{'cells': [[1, 2]]}]), [(1, 1), (2, 1), (3, 1)]


def test_a_building_s_base_wall_stands_at_one_height():
    zone, under = base_zone()
    field = rows_field(zone, under=under)
    high = [field[0].get((x, 2), field[1].get((x, 2), (None,))[0]) for x in (2, 3, 4)]
    assert high == [1.81] * 3, 'one wall: a course over the walk at its foot, no tooth at its end'
