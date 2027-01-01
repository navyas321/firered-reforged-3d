"""BUG-5e1a7c83: ICEFALL ENTRANCE's landing stood in two square corners at the water. A cave floor's outer corner at still water is cut
round (half a cell, the crest's radius) with its bank and foam; what is walked is unchanged."""
import math

import made_ground
import made_water
from test_cave_water_turns import _inside, _zone

ROWS = ('########', '#~~~~~~#', '#~~..~~#', '#~~..~~#', '#~~~~~~#', '########')      # floor two cells square in a pool
TURNS = {(3, 2, -1, -1), (4, 2, 1, -1), (3, 3, -1, 1), (4, 3, 1, 1)}


def _made():
    zone = _zone(ROWS)
    found = {}
    shapes = made_ground.faces(zone, {'r': 1.0}, lambda role: 'cave', found)
    half = made_ground.surface(zone, {'r': 1.0})
    rock = {(i // 2, j // 2): h for (i, j), (h, role) in half.items() if role == 'lid'}
    wet = {(x, z) for z, row in enumerate(ROWS) for x, c in enumerate(row) if c == '~'}
    sheet, band = made_water.shapes(zone, wet, rock=rock, turns=found)
    return shapes, found, sheet, band


def _corner(turn):
    """The cell's centre and whether a point lies in the quarter of the cell toward its water corner."""
    x, z, a, b = turn
    centre = (x + 0.5, z + 0.5)
    return centre, lambda p: -1e-4 <= (p[0] - centre[0]) * a <= 0.5 + 1e-4 and -1e-4 <= (p[2] - centre[1]) * b <= 0.5 + 1e-4


def _points(shapes):
    for role, pieces in shapes.items():
        for piece in pieces:
            lines = piece if role.startswith('course') or role.startswith('bank') else [piece]
            yield role, [p for line in lines for p in line]


def test_the_floor_and_its_bank_end_round():
    shapes, found, _, _ = _made()
    assert {k for k in found if len(k) == 4} == TURNS
    for turn in TURNS:
        centre, within = _corner(turn)
        on_arc = set()
        for role, points in _points(shapes):
            if role == 'bed' or not all(within(p) for p in points):
                continue
            for p in points:
                r = math.hypot(p[0] - centre[0], p[2] - centre[1])
                assert r <= 0.5 + 1e-3, (turn, role, p)
                if abs(r - 0.5) < 1e-3 and abs(p[1]) < 1e-6:
                    on_arc.add((round(p[0], 3), round(p[2], 3)))
        around = sorted(math.degrees(math.atan2(abs(p[1] - centre[1]), abs(p[0] - centre[0]))) for p in on_arc)
        assert len(around) >= 5 and around[0] < 1 and around[-1] > 89 and max(b - a for a, b in zip(around, around[1:])) <= 30, (turn, around)


def test_the_water_and_its_foam_follow_the_corner_and_the_bed_lies_under_it():
    shapes, _, sheet, band = _made()
    tris = [[(c[0][0], c[0][2]) for c in sheet[n:n + 3]] for n in range(0, len(sheet), 3)]
    for turn in TURNS:
        x, z, a, b = turn
        centre, within = _corner(turn)
        outside = [(centre[0] + a * i / 50, centre[1] + b * k / 50) for i in range(1, 25) for k in range(1, 25)
                   if math.hypot(i / 50, k / 50) > 0.52]
        assert not [p for p in outside if not any(_inside(p, t) for t in tris)], turn
        foam = {(round(c[0][0], 3), round(c[0][2], 3)) for c in band if within(c[0]) and abs(math.hypot(c[0][0] - centre[0], c[0][2] - centre[1]) - 0.5) < 0.02}
        assert len(foam) >= 4, (turn, foam)
        assert not [c for c in band if within(c[0]) and math.hypot(c[0][0] - centre[0], c[0][2] - centre[1]) < 0.47], turn
        assert [q for q in shapes['bed'] if all(within(p) and p[1] < -0.3 for p in q)], turn
