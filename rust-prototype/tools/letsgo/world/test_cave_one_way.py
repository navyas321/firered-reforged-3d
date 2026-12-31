"""A made cave's stone runs one way round every wall (BUG-5e1a7c8f, design/cave-water-turns-one-way-design-1231.md, rule U): the
picture's place grows toward the right of one who looks at the face, a round closes on a whole count. Made-up fields only."""
import math

import pytest

import made_ground
from test_cave_round_turns import _shapes

BLOCK = ('........', '........', '..####..', '..####..', '..####..', '........', '........')      # rock 4 by 3 on a floor
ROOM = ('##########', '##########', '##......##', '##......##', '##......##', '##......##', '##......##', '##########', '##########')
CUT = ('#######', '#######', '.......', '.......')
TEE = ('.......', '.#####.', '...#...', '...#...', '.......')


def _outward(side):
    return [sum(line[0][k] - line[-1][k] for line in side) for k in (0, 2)]


def _ends(side):
    """(the line on the looker's left, the one on his right) as indexes of the side's two lines."""
    n = _outward(side)
    right = (n[1], -n[0])
    d = [(side[1][0][k] + side[1][-1][k]) - (side[0][0][k] + side[0][-1][k]) for k in (0, 2)]
    return (0, 1) if d[0] * right[0] + d[1] * right[1] > 0 else (1, 0)


def _backward(shapes):
    """The sides whose picture does not grow toward the looker's right."""
    out = []
    for side in shapes['course_cave']:
        l, r = _ends(side)
        if not side.us[r][1] > side.us[l][1] + 1e-6:
            out.append((tuple(side[l][-1]), tuple(side[r][-1]), side.us))
    return out


def test_a_block_of_rock_reads_its_stone_one_way_on_all_four_faces():
    assert _backward(_shapes(BLOCK)) == []


def test_no_turn_folds_the_stone():
    """At each round turn the places of the five upright lines run strictly up."""
    shapes = _shapes(BLOCK)
    for box in ((2, 2, 3, 3), (5, 2, 6, 3), (2, 4, 3, 5), (5, 4, 6, 5)):
        turn = [s for s in shapes['course_cave'] if all(box[0] - 1e-3 <= p[0] <= box[2] + 1e-3 and box[1] - 1e-3 <= p[2] <= box[3] + 1e-3 for line in s for p in line)]
        assert len(turn) == made_ground.CHORDS, (box, len(turn))
        places = [(s.us[_ends(s)[0]][1], s.us[_ends(s)[1]][1]) for s in turn]
        assert all(b > a for a, b in places), (box, places)


def test_a_round_closes_on_a_whole_count_of_pictures():
    shapes = _shapes(BLOCK)
    length = max(s.round for s in shapes['course_cave'])      # (the block's outer wall)
    wall = [s for s in shapes['course_cave'] if s.round == length]
    assert length > 0 and len(wall) > 8
    made_ground.stretch(shapes['course_cave'], 0.51)
    top = max(made_ground.cave_along(s, s[i], s[i][-1]) for s in wall for i in (0, 1))
    assert abs(top * 0.51 - round(top * 0.51)) < 1e-6 and round(top * 0.51) >= 1
    assert abs(round(top * 0.51) - length * 0.51) <= 0.05 * length * 0.51, (length, top)


def test_a_room_s_own_wall_runs_one_way_too():
    assert _backward(_shapes(ROOM)) == []


def test_a_wall_that_ends_starts_at_nothing():
    shapes = _shapes(CUT)
    places = [u for s in shapes['course_cave'] for line in s.us for u in line]
    assert {s.round for s in shapes['course_cave']} == {0.0} and min(places) == 0.0


def test_a_line_two_faces_share_reads_one_place():
    """One place on a shared upright line, whatever stands on it: a wall one course high running on as one of three."""
    zone_shapes = _shapes(('..........', '.###......', '.###......', '..........'))
    seen = {}
    for side in zone_shapes['course_cave']:
        if tuple(side[0][0]) == tuple(side[1][0]):
            continue      # (a valley's fan: its foot reads the chord's middle)
        for i, line in enumerate(side):
            seen.setdefault((round(line[-1][0], 3), round(line[-1][2], 3), round(line[0][0], 3), round(line[0][2], 3)), set()).add(round(side.us[i][1], 4))
    lengths = {s.round for s in zone_shapes['course_cave']}
    two = {key: places for key, places in seen.items() if len(places) > 1}
    assert len(two) == 1 and all(sorted(p) == [0.0, round(max(lengths), 4)] for p in two.values()), two      # where the round meets itself


def test_a_line_of_three_goes_on_along_its_own_face():
    line = lambda x, z: [(x, 0.0, z + 0.5), (x, 1.0, z)]
    side = lambda a, b: made_ground.Turned((line(*a), line(*b)))
    west, east, branch = side((0, 0), (1, 0)), side((1, 0), (2, 0)), made_ground.Turned((line(1, 0), [(1.5, 0.0, -1.0), (1.0, 1.0, -1.0)]))
    made_ground.one_way(dict(course_cave=[west, branch, east]))
    assert west.us[1][1] == east.us[0][1] > 0 and branch.us[0][1] == 0.0
