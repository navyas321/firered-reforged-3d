"""BUG-5e1a7c83 (D-2364): an inner turn rule R skipped, two flat pieces from one foot point meeting square at the crest, runs its crest
round that foot point. Made-up pieces, and ICEFALL CAVE 1F of a made world (FR3D_MADE_WORLD) where one is named."""
import math
import os
from pathlib import Path

import pytest

import made_ground

F, C0, C, C1 = (14.0, 0.0, 9.0), (14.0, 1.0, 9.5), (13.5, 1.0, 9.5), (13.5, 1.0, 9.0)
SQUARE = {'course_cave': [([F, C0], [F, C]), ([F, C], [F, C1])], 'lid': []}


def _square(shapes):
    """[(foot, crest corner)] of the pairs of pieces still square."""
    sides = [s for s in shapes.get('course_cave', ()) if len(s[0]) == 2]
    out = []
    for a in sides:
        for b in sides:
            f, c = a[1]
            if b[0] == a[1] and a[0][0] == a[1][0] == b[1][0] and a is not b:
                c0, c1 = a[0][1], b[1][1]
                axis = lambda p: min(abs(p[0] - f[0]), abs(p[2] - f[2])) < 0.02 and math.dist(p[::2], f[::2]) > 0.2
                if axis(c0) and axis(c1) and math.dist((c0[0] + c1[0] - f[0], c0[2] + c1[2] - f[2]), c[::2]) < 0.02:
                    out.append((f, c))
    return out


def test_a_square_inner_turn_runs_its_crest_round_its_foot():
    assert _square(SQUARE)
    got = made_ground.square_turns(SQUARE, set())
    assert not _square(got)
    sides = got['course_cave']
    assert len(sides) == 3 and sides[0][0] == [F, C0] and sides[-1][1] == [F, C1]
    for (a, b), (c, _) in zip(sides, sides[1:]):
        assert b == c
    for a, _ in sides[1:]:
        assert a[0] == F and math.isclose(math.dist(a[1][::2], F[::2]), 0.5, abs_tol=1e-3)
    # the top reaches the new crest: a piece from the old corner to each chord, looking up
    assert len(got['lid']) == 3 and all(p[0] == C for p in got['lid'])
    for p in got['lid']:
        assert (p[1][2] - p[0][2]) * (p[2][0] - p[0][0]) - (p[1][0] - p[0][0]) * (p[2][2] - p[0][2]) > 0


def test_a_square_turn_by_a_cell_that_keeps_its_corner_stays():
    assert made_ground.square_turns(SQUARE, {(13, 9)}) == SQUARE


@pytest.mark.skipif(not os.environ.get('FR3D_MADE_WORLD'), reason='no made world named')
def test_icefall_1f_has_no_square_inner_turn():
    from test_cave_round_turns import ROW
    from test_cave_stairs_closed import _made, holes
    zone = _made(Path(os.environ['FR3D_MADE_WORLD']), 'icefall_cave_1f')
    shapes = made_ground.faces(zone, {'r': 1.0}, ROW)
    left = {(f[0], f[2]) for f, _ in _square(shapes)}
    assert not left & {(14.0, 9.0), (13.0, 10.0), (6.0, 11.0)}, left
    got = holes(shapes, [(13, 9), (12, 10), (5, 11)], len(zone['cells'][0]), len(zone['cells']))
    assert not got, got[:8]
