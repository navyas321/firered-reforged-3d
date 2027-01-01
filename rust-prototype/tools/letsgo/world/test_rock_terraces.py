"""FireRed's rock read as a contour map (made_ground.rock_terraces, BUG-5e1a7bc1, design/rock-steps-joints-1231.md)."""
import json
import os

import pytest

import made_ground

WORLD = os.environ.get('FIRERED_STANDING_WORLD', '')
NEEDS_WORLD = pytest.mark.skipif(not os.path.isfile(os.path.join(WORLD, 'data', 'world.json')), reason='no standing world')


def zone(rows, lines, **more):
    """A route of `rows` ('#' rock) at one height, its lines as `lines`."""
    return dict({'kind': 'route', 'width': len(rows[0]), 'height': len(rows), 'cells': rows, 'walls': [r.replace('#', 'r').replace('.', ' ') for r in rows],
                 'heights': [[0] * len(rows[0]) for _ in rows], 'rock_lines': lines}, **more)


def test_each_line_climbs_half_a_course_and_the_rock_between_two_is_one_terrace():
    got = made_ground.rock_terraces(zone(['.#######', '.#######'], [' 4444555', ' 4444555']))
    assert [got[x, 0] for x in range(1, 8)] == [0.5, 1.0, 1.5, 2.0, 2.0, 2.0, 2.0]
    assert [got[x, 1] for x in range(1, 8)] == [got[x, 0] for x in range(1, 8)]


def test_a_mass_of_three_lines_keeps_its_heights():
    assert made_ground.rock_terraces(zone(['.######'], [' 444555'])) == {}


def test_a_place_without_lines_keeps_its_heights():
    z = zone(['.#######'], [' 4444555'])
    del z['rock_lines']
    assert made_ground.rock_terraces(z) == {}


def test_a_walk_at_a_lines_end_says_nothing_and_a_walk_beside_a_line_less_side_holds_its_height():
    # the walk north of the first step lies at its line's end: it gives that terrace no height
    z = zone(['....   ', '.##### '], ['       ', ' 44445 '])
    z['heights'][0] = [300] * 7
    got = made_ground.rock_terraces(z)
    assert [got[x, 1] for x in range(1, 6)] == [0.5, 1.0, 1.5, 2.0, 2.0]
    # the walk east of the top bears no line toward it: the top stands at that walk
    z['cells'][1], z['heights'][1][6] = '.#####.', 400
    assert made_ground.rock_terraces(z)[5, 1] == 4.0


def real(place):
    """(zone with its lines, {rock cell: height today}, the terraces) of one place of the standing world."""
    import sys
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'layers'))
    import wall_kinds
    with open(os.path.join(WORLD, 'data', 'world.json'), encoding='utf-8') as f:
        drawn = {m['id']: m for m in json.load(f)['maps']}[place]
    with open(os.path.join(WORLD, 'assets', 'letsgo', 'world', 'zones', place + '.json'), encoding='utf-8') as f:
        z = json.load(f)
    z = dict(z, rock_lines=wall_kinds.line_rows(drawn, z['cells']))
    tops, faces = made_ground.rock_field(z)
    now = {**tops, **{c: v[0] for c, v in faces.items()}}
    return z, now, made_ground.rock_terraces(z, now)


def borders(z, heights, window):
    """(steps with no line, lines that lie flat, lines that step backward) between rock cells of the window (x0, x1, z0, z1)."""
    x0, x1, z0, z1 = window
    sides = {(x, v): made_ground.LINE_SIDES[z['rock_lines'][v][x]] for v in range(z0, z1 + 1) for x in range(x0, x1 + 1)
             if z['rock_lines'][v][x] in made_ground.LINE_SIDES and (x, v) in heights}
    loose = flat = backward = 0
    for (x, v), s in sides.items():
        for q in ((x + 1, v), (x, v + 1)):
            if q not in sides:
                continue
            t = sides[q]
            drawn = ('W' in t) - ('E' in s) if q[1] == v else ('N' in t) - ('S' in s)
            climbed = heights[q] - heights[x, v]
            loose += not drawn and abs(climbed) > 0.01
            flat += bool(drawn) and abs(climbed) < 0.01
            backward += bool(drawn) and abs(climbed) > 0.01 and climbed * drawn < 0
    return loose, flat, backward


def triples(z, heights, window):
    """The corner points of the window where rock stands at three heights or more."""
    x0, x1, z0, z1 = window
    out = []
    for v in range(z0 + 1, z1 + 1):
        for x in range(x0 + 1, x1 + 1):
            four = [(x - 1, v - 1), (x, v - 1), (x - 1, v), (x, v)]
            if all(z['rock_lines'][c[1]][c[0]] in made_ground.LINE_SIDES and c in heights for c in four) and len({round(heights[c], 2) for c in four}) > 2:
                out.append((x, v))
    return out


LEFT, RIGHT = (3, 9, 54, 64), (15, 23, 16, 28)


@NEEDS_WORLD
def test_sevaults_two_places_follow_the_drawn_lines():
    z, now, new = real('sevault_canyon')
    stands = {**now, **new}
    assert borders(z, stands, LEFT) == (0, 0, 0)
    assert borders(z, stands, RIGHT) == (0, 0, 0)
    assert [stands[x, 57] for x in (6, 5, 4, 3, 2)] == [2.81, 3.31, 4.31, 4.81, 4.81]
    assert [stands[x, 23] for x in (18, 19, 20, 21, 22)] == [3.31, 3.81, 4.31, 4.81, 5.31]
    assert triples(z, stands, LEFT) == []
    assert triples(z, stands, RIGHT) in ([], [(19, 16)])


@NEEDS_WORLD
def test_four_islands_rows_climb_in_three_low_steps():
    z, now, new = real('four_island')
    assert [({**now, **new})[x, 14] for x in (41, 42, 43)] == [0.81, 1.31, 1.81]


PLACES = ('sevault_canyon', 'four_island', 'kindle_road', 'sevault_canyon_entrance', 'cape_brink')


def laid_heights(z):
    """{half cell: height} of the place's drawn ground."""
    return {q: v[0] for q, v in made_ground.surface(made_ground.laid(z), {}).items()}


def test_the_heights_are_laid_on_the_rock():
    z = zone(['.#######', '.#######'], [' 4444555', ' 4444555'])
    tops, faces = made_ground.rock_field(z)
    assert [faces[x, 0][0] for x in range(1, 8)] == [0.5, 1.0, 1.5, 2.0, 2.0, 2.0, 2.0]


@NEEDS_WORLD
@pytest.mark.parametrize('place', PLACES)
def test_no_walked_cell_beside_a_new_height_moves(place):
    z, _, _ = real(place)
    plain = {k: v for k, v in z.items() if k != 'rock_lines'}
    before, after = laid_heights(plain), laid_heights(z)
    walked = lambda x, v: 0 <= v < z['height'] and 0 <= x < z['width'] and z['cells'][v][x] not in '#~ '
    old, new = (made_ground.rock_field(a) for a in (plain, z))
    high = lambda field: {**field[0], **{c: f[0] for c, f in field[1].items()}}
    old, new = high(old), high(new)
    changed = {c for c in new if abs(new[c] - old.get(c, new[c])) > 0.01}
    assert changed
    beside = {(x + a, v + b) for x, v in changed for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)) if walked(x + a, v + b)}
    moved = sorted(c for c in beside for q in ((2 * c[0] + i, 2 * c[1] + k) for i in (0, 1) for k in (0, 1))
                   if q in before and abs(before[q] - after.get(q, -99)) > 0.001)
    assert moved == [], 'walked cells beside new rock heights whose own height moved'
    print('%s: %d walked cells beside a new height: %s' % (place, len(beside), sorted(beside)))
