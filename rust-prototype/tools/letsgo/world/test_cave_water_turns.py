"""A made cave's wall turns round at still water too (BUG-5e1a7c83, design/cave-water-turns-one-way-design-1231.md, rule W), and the water
runs in to the leaning rock. Made-up fields only."""
import math

import pytest

import made_ground
import made_water
from test_cave_round_turns import _edges

ROWS = ('########', '#~~~~~~#', '#~~~~~~#', '#~~#####', '#~~#####', '#~~#####', '########')      # rock's corner (3, 3) in a pool
R, C = (3, 3), (4.0, 4.0)      # its cell and the cell's inner corner
INNER = ('#######', '#~~~~~#', '#~~~~~#', '#~~~~~#', '#######')


def _zone(rows, heights=None):
    zone = dict(zone='z', kind='cave', width=len(rows[0]), height=len(rows), cells=list(rows), origin=[0, 0],
                walls=[''.join('r' if c == '#' else ' ' for c in row) for row in rows])
    if heights:
        zone['heights'] = heights
    return zone


def _made(zone):
    found = {}
    shapes = made_ground.faces(zone, {'r': 1.0}, lambda role: 'cave', found)
    half = made_ground.surface(zone, {'r': 1.0})
    rock = {(i // 2, j // 2): h for (i, j), (h, role) in half.items() if role == 'lid'}
    wet = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == '~'}
    return shapes, found, rock, wet


def _sheet(zone, turns=True):
    shapes, found, rock, wet = _made(zone)
    sheet, band = made_water.shapes(zone, wet, rock=rock, turns=found if turns else None)
    return sheet, band


def _r(zone):
    level = made_water.levels(zone)[1, 1]
    return 1 - 0.5 * (level + made_ground.BED) / (1.0 + made_ground.BED)


def _inside(p, t):
    sign = [(b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) for a, b in zip(t, t[1:] + t[:1])]
    return all(s >= -1e-6 for s in sign) or all(s <= 1e-6 for s in sign)


def test_a_rock_s_corner_in_water_turns_round_on_its_bed():
    shapes, found, _, _ = _made(_zone(ROWS))
    assert found == {R: (1, 1)}
    edges = _edges(shapes, -made_ground.BED, (3, 3, 4, 4))
    assert len(edges) == made_ground.CHORDS and all(abs(math.hypot(p[0] - C[0], p[1] - C[1]) - 1.0) < 2e-4 for e in edges for p in e), edges
    bed = [q for q in shapes['bed'] if all(3 - 1e-3 <= p[0] <= 4 + 1e-3 and 3 - 1e-3 <= p[2] <= 4 + 1e-3 for p in q)]
    assert bed, 'bed laid under the corner'


def test_the_water_reaches_the_round_rock_everywhere():
    zone = _zone(ROWS)
    sheet, _ = _sheet(zone)
    tris = [[(c[0][0], c[0][2]) for c in sheet[n:n + 3]] for n in range(0, len(sheet), 3)]
    r = _r(zone)
    assert r < 0.95
    bare = [(x / 50, z / 50) for x in range(150, 200) for z in range(150, 200)
            if math.hypot(x / 50 + 0.01 - C[0], z / 50 + 0.01 - C[1]) > r + 0.02 and not any(_inside((x / 50 + 0.01, z / 50 + 0.01), t) for t in tris)]
    assert not bare, (len(bare), bare[:4])


def test_the_foam_runs_round_with_the_rock():
    zone = _zone(ROWS)
    _, band = _sheet(zone)
    r = _r(zone)
    row = {(round(c[0][0], 4), round(c[0][2], 4)) for c in band if 3 < c[0][0] < 4 and 3 < c[0][2] < 4 and abs(math.hypot(c[0][0] - C[0], c[0][2] - C[1]) - r) < 0.01}
    around = sorted(row, key=lambda p: math.atan2(C[0] - p[0], C[1] - p[1]))
    assert len(around) >= made_ground.CHORDS - 1, around


def test_a_pool_s_inner_corner_turns_and_its_water_is_as_it_was():
    zone = _zone(INNER)
    assert _sheet(zone) == _sheet(zone, turns=False)
    shapes, found, _, _ = _made(zone)
    assert found == {}
    edges = _edges(shapes, 1.0, (0.5, 0.5, 1.0, 1.0))
    assert len(edges) == made_ground.CHORDS, edges


def test_a_corner_of_two_crests_stays_a_valley():
    heights = [[0] * 7 for _ in range(5)]
    heights[0] = [25] * 7
    for z in range(1, 5):
        heights[z][0] = 31
    shapes, _, _, _ = _made(_zone(INNER, heights))
    assert len(_edges(shapes, 1.25, (0.5, 0.5, 1.0, 1.0))) < made_ground.CHORDS


def test_a_cave_with_no_fall_has_its_water_in_under_its_walls():
    zone = _zone(INNER)
    sheet, _ = _sheet(zone, turns=False)
    assert min(c[0][0] for c in sheet) < 1 - 0.05 and max(c[0][0] for c in sheet) > 6.05
