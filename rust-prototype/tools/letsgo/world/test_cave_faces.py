"""A made cave's corners (BUG-5e1a7c44, design cave-corners 12-28): rock stands on whole courses and comes down one level at a time, the
fold of a half cell never bends a line, and the picture on a slanting side is at its own size, on the writer a cave with a rock row uses."""
import itertools
import math
import random
import struct

import pytest

import made_ground
import make_zone

ROW = lambda role: 'cave'
ROWS = [dict(up=u, back=u * 0.5, up_value=u, fringe=None, colour=(255, 255, 255, 255)) for u in (0.0, 1.0)]
WEAR = {'course_cave': (None, {'whole': dict(high=1.0, rows=ROWS, material=0, rate=0.5, donor='d')}, 1.0)}
MOST = 2.0              # the figure the count of stretched faces uses (reports/cave-corner-count-1228.md)


def _cave(*cells, heights=None, floor=None, kinds=None, walls=None):
    out = dict(zone='z', kind='cave', width=len(cells[0]), height=len(cells), cells=list(cells),
               walls=walls or [''.join('r' if c == '#' else ' ' for c in row) for row in cells])
    for key, value in (('heights', heights), ('floor', floor), ('floor_kinds', kinds)):
        if value:
            out[key] = value
    return out


def _sides(zone):
    return made_ground.faces(zone, {'r': 1.0}, ROW)['course_cave']


def _quads(zone):
    """[four of ((x, y, z) in cells, (u, v))] of the made cave's coursed sides."""
    model = made_ground.model_of({'course_cave': _sides(zone)}, WEAR, dict(textures=[], materials=[{}]))['meshes'][-1]
    s = made_ground.UNITS
    points = [(tuple(round(c / s, 4) for c in v[:3]), (v[8], v[9])) for v in
              (struct.unpack_from('<12f', model['data'], at) for at in range(0, len(model['data']), 52))]
    return [points[k:k + 4] for k in range(0, len(points), 4)]


def _faces(zone):
    """[((three points), (their picture places))], the triangles that have an area."""
    out = []
    for q in _quads(zone):
        for three in ((q[0], q[1], q[2]), (q[0], q[2], q[3])):
            at, uv = [p for p, _ in three], [t for _, t in three]
            if _normal(at):
                out.append((at, uv))
    return out


def _normal(at):
    u, v = [at[1][i] - at[0][i] for i in range(3)], [at[2][i] - at[0][i] for i in range(3)]
    n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    length = math.sqrt(sum(c * c for c in n))
    return [c / length for c in n] if length > 1e-6 else None


def _scales(at, uv):
    """The two lengths a unit of picture covers on a face, the longer and the shorter, measured in the face's own plane (infinite: pinched)."""
    u, v = [at[1][i] - at[0][i] for i in range(3)], [at[2][i] - at[0][i] for i in range(3)]
    long_ = math.sqrt(sum(c * c for c in u))
    x = [c / long_ for c in u]
    along = sum(a * b for a, b in zip(v, x))
    up = math.sqrt(max(sum(c * c for c in v) - along * along, 0.0))
    p, q = [uv[1][i] - uv[0][i] for i in range(2)], [uv[2][i] - uv[0][i] for i in range(2)]
    a, c = p[0] / long_, p[1] / long_
    b, d = (q[0] - a * along) / up, (q[1] - c * along) / up
    trace, det = a * a + b * b + c * c + d * d, (a * d - b * c) ** 2
    root = math.sqrt(max(trace * trace - 4 * det, 0.0))
    least, most = (trace - root) / 2, (trace + root) / 2
    return (1 / math.sqrt(least) if least > 1e-12 else math.inf), 1 / math.sqrt(most)


def _straight():
    """How far a unit of picture goes along and up a straight wall of the same course."""
    faces = [f for f in _faces(_cave('#' * 7, '#' * 7, '.' * 7)) if all(1 <= p[0] <= 6 and 1.4 <= p[2] <= 2.1 for p in f[0])]
    at, uv = faces[0]
    along = 2.0      # the course's rate 0.5
    low, high = min(at, key=lambda p: p[1]), max(at, key=lambda p: p[1])
    return along, math.hypot(high[1] - low[1], high[2] - low[2])


def _stretch(at, uv, straight):
    """How many to 1 the picture is stretched against a straight wall of the same course."""
    long_, short = _scales(at, [(u * straight[0], v * straight[1]) for u, v in uv])
    return long_ / short


BLOCK = ('.....', '.##..', '.##..', '.....')
CAVES = {
    'a block that turns four corners': _cave(*BLOCK),
    'a wall with an inside turn': _cave('####', '#...', '#...', '#...'),
    'rock that steps back and forward': _cave('#####', '##.##', '#...#', '.....'),
}


@pytest.mark.parametrize('name', sorted(CAVES))
def test_no_cave_face_stretches_its_picture_more_than_2_to_1(name):
    straight = _straight()
    faces = _faces(CAVES[name])
    bad = [(round(_stretch(at, uv, straight), 1), at) for at, uv in faces if _stretch(at, uv, straight) > MOST + 1e-3]
    assert faces and not bad, '%d of %d faces; the worst %s' % (len(bad), len(faces), max(bad))


def test_a_cave_wall_s_picture_runs_on_round_an_outer_turn():
    faces = _faces(CAVES['a block that turns four corners'])
    torn, seen = [], 0
    for i, (at, uv) in enumerate(faces):
        for bt, bv in faces[i + 1:]:
            if sum(a * b for a, b in zip(_normal(at), _normal(bt))) > 0.95:
                continue
            shared = [(p, q) for p, a in enumerate(at) for q, b in enumerate(bt) if math.dist(a, b) < 1e-4]
            if len(shared) < 2:
                continue
            seen += 1
            (p, q), (r, s) = shared[0], shared[1]
            first, second = [uv[p][k] - bv[q][k] for k in (0, 1)], [uv[r][k] - bv[s][k] for k in (0, 1)]
            if any(abs(first[k] - second[k]) > 0.02 or abs(first[k] - round(first[k])) > 0.02 for k in (0, 1)):
                torn.append((at[p], at[r]))
    assert seen and not torn, '%d of %d edges where the picture breaks; the first %s' % (len(torn), seen, torn[:1])


# four blocks of 4 by 4: floor at 0, floor at `east`, rock, rock
def _blocks(east):
    return _cave(*['........'] * 4 + ['########'] * 4, heights=[[0] * 4 + [east] * 4 for _ in range(8)])


FALL = _cave(*['##...##'] * 8, heights=[[h] * 7 for h in (200, 200, 175, 125, 75, 25, 0, 0)],
             floor=['  ccc  '] * 2 + ['  aaa  '] * 4 + ['  ccc  '] * 2, kinds=dict(c='cave', a='waterfall'))
ICEFALL = _cave('....~~~~~...#', '####.....####', '####.....####', '####.....####', '####.....####', '####.....####', '####.....####',
                '####.....####', '###~~~~~~~###',
                floor=['cccccccccccc ', '    aaaaa    ', '    aaaaa    ', '    aaaaa    ', '    aaaaa    ', '    aaaaa    ', '    aaaaa    ',
                       '    aaaaa    ', '   ccccccc   '],
                walls=['            r', 'rrrr     rrrr', 'rrrr     rrrr', 'rrrr     rrrr', 'rrrr     rrrr', 'rrrr     rrrr', 'rrrr     rrrr',
                       'rrrr     rrrr', 'rrr       rrr'],
                heights=[[381] * 4 + [350] * 5 + [381] * 4, [381] * 4 + [325] * 5 + [381] * 4, [381] * 3 + [275] * 7 + [381] * 3,
                         [381] * 2 + [225] * 9 + [381] * 2, [381] + [175] * 12, [125] * 13, [31] + [75] * 12, [31] * 2 + [25] * 11,
                         [31] * 3 + [0] * 7 + [25] * 3],
                kinds=dict(c='cave', l='ladder', a='waterfall'))
SPA = _cave('############', '#.##########', '#.##..######', '#.########..', '............', '............', '####.#######',
            floor=['            ', ' c          ', ' c  aa      ', ' c        ec', 'cccccccccccc', 'cccccccccccc', '    x       '],
            walls=['rrrrrrrrrrrr', 'r rrrrrrrrrr', 'r rr  rrrrrr', 'r rrrrrrrr  ', '            ', '            ', 'rrrr rrrrrrr'],
            heights=[[100] * 4 + [194] * 2 + [0] * 2 + [100] * 4, [100] * 4 + [144] * 2 + [0] * 2 + [100] * 4,
                     [100] * 3 + [0, 94, 94, 69, 69] + [100] * 4, [100] * 4 + [69] * 4 + [100] * 4, [100] * 12, [100] * 12,
                     [100] * 4 + [50] + [100] * 7],
            kinds=dict(x='stairs', c='cave', a='waterfall', e='pale'))


def test_a_cave_s_rock_stands_on_whole_courses():
    half = made_ground.surface(_blocks(50), {'r': 1.0})
    heights = sorted({h for h, role in half.values() if role == 'lid'})
    assert heights and all(abs(h - round(h)) < 1e-6 for h in heights), heights


def _bent(line):
    a, b = line[0], line[-1]
    d = [b[i] - a[i] for i in range(3)]
    long_ = sum(c * c for c in d)
    for p in line[1:-1]:
        v = [p[i] - a[i] for i in range(3)]
        t = sum(x * y for x, y in zip(v, d)) / long_ if long_ else 0.0
        if math.dist(v, [c * t for c in d]) > 1e-3:
            return True
    return False


@pytest.mark.parametrize('zone', [_blocks(50), _blocks(200), FALL, ICEFALL, SPA], ids=['blocks', 'ledge', 'fall', 'icefall', 'ember_spa'])
def test_no_line_of_a_cave_s_side_bends(zone):
    inside = lambda side: all(1 <= p[0] <= zone['width'] - 1 and 1 <= p[2] <= zone['height'] - 1 for line in side for p in line)
    bent = [line for side in _sides(zone) if inside(side) for line in side if _bent(line)]
    assert not bent, '%d bent lines; the first %s' % (len(bent), bent[0])


def test_a_rock_half_cell_comes_down_to_the_next_level():
    leans = lambda line: abs(line[-1][0] - line[0][0]) > 1e-6 or abs(line[-1][2] - line[0][2]) > 1e-6
    # the mass's slopes; an upright side (the step between the two floors) stands as tall as its two grounds lie apart
    high = [side for side in _sides(_blocks(200)) if any(leans(line) and line[-1][1] - line[0][1] > 1.5 + 1e-6 for line in side)]
    assert not high, '%d sides climb over a course and a half; the first %s' % (len(high), high[0])


def test_the_fold_of_three_heights_is_whole_sides():
    one = made_ground.slope_sides([(0, 0.0, 0.5), (0.5, 0.25, 0.5), (0.5, 1.0, 0), (0, 1.0, 0)])
    assert len(one) == 1 and [len(line) for line in one[0]] == [2, 2], one
    for corners in ([(0, 1.0, 0), (0, 0.25, 0.5), (0.5, 0.0, 0.5), (0.5, 0.5, 0)], [(0, 0.25, 0), (0.5, 1.0, 0), (0.5, 0.0, 0.5), (0, 1.0, 0.5)]):
        two = made_ground.slope_sides(corners)
        assert len(two) == 2 and all(len(line) == 2 for side in two for line in side), two


def test_a_low_cave_side_wears_its_course_cut_from_the_crest():
    low = [q for q in _quads(_blocks(50)) if abs(max(p[1] for p, _ in q) - min(p[1] for p, _ in q) - 0.5) < 1e-3]
    assert low
    for q in low:      # each line that rises; a sliver's line that is a point is foot and crest at once
        for x, z in {(round(p[0], 4), round(p[2], 4)) for p, _ in q}:
            line = sorted(((p[1], round(t[1], 3)) for p, t in q if (round(p[0], 4), round(p[2], 4)) == (x, z)))
            if line[-1][0] - line[0][0] > 1e-3:
                assert {v for y, v in line if y - line[0][0] < 1e-3} == {0.5} and {v for y, v in line if line[-1][0] - y < 1e-3} == {1.0}, q


def _under_rock(shapes, m):
    """Whether the point `m` lies under a coursed side or a top (where a ground runs in under the rock, its edge ends there)."""
    import test_made_ground
    rock = test_made_ground.triangles({r: v for r, v in shapes.items() if r == 'lid' or r.startswith(made_ground.COURSED)})
    for a, b, c in rock:
        area = (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])
        if abs(area) > 1e-9:
            u = ((m[0] - a[0]) * (c[2] - a[2]) - (m[2] - a[2]) * (c[0] - a[0])) / area
            v = ((b[0] - a[0]) * (m[2] - a[2]) - (b[2] - a[2]) * (m[0] - a[0])) / area
            if min(u, v, 1 - u - v) >= -1e-3 and a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]) >= m[1] - 0.01:
                return True
        else:      # an upright side: the point on its line in plan, the side reaching its height
            for p, q in ((a, b), (b, c), (a, c)):
                d = q[0] - p[0], q[2] - p[2]
                n = d[0] ** 2 + d[1] ** 2
                t = ((m[0] - p[0]) * d[0] + (m[2] - p[2]) * d[1]) / n if n > 1e-12 else 0.0
                if 0 <= t <= 1 and math.hypot(m[0] - p[0] - t * d[0], m[2] - p[2] - t * d[1]) < 2e-3 and max(a[1], b[1], c[1]) >= m[1] - 0.01:
                    return True
    return False


def test_every_edge_of_a_cave_s_coursed_rock_is_shared(monkeypatch):
    """test_made_ground's own made fields, seen with the rock row, which writes the sides the first one never asks. An edge is shared, or
    it lies wholly under a coursed side or a top (a higher ground that runs in under the rock ends inside it, BUG-5e1a7c83)."""
    import test_made_ground
    chance = random.Random(1225)
    bad = []
    for n in range(60):
        cells, walls, heights, half, block = [], [], [], {}, {}
        for z in range(6):
            rows = ['', '', []]
            for x in range(6):
                at_ = (x // 2, z // 2)
                if at_ not in block:
                    block[at_] = chance.choice(((0.31, 'ground'), (1.31, 'ground'), (2.31, 'lid'), (3.31, 'lid'), (4.31, 'lid')))
                h, role = block[at_]
                rows[0] += '#' if role == 'lid' else '.'
                rows[1] += 'r' if role == 'lid' else ' '
                rows[2].append(round(h * 100))
                for i in (2 * x, 2 * x + 1):
                    half[i, 2 * z] = half[i, 2 * z + 1] = (h, role)
            for into, one in zip((cells, walls, heights), rows):
                into.append(one)
        zone = dict(zone='z', kind='cave', width=6, height=6, cells=cells, walls=walls, heights=heights)
        monkeypatch.setattr(made_ground, 'surface', lambda z, t, half=half: dict(half))
        shapes = made_ground.faces(zone, {'r': 1.0}, ROW)
        left = [m for m in test_made_ground.unshared(test_made_ground.triangles(shapes), (0.76, 0.76, 5.24, 5.24)) if not _under_rock(shapes, m)]
        if left:
            bad.append((n, left[:3]))
    assert not bad, (len(bad), bad[:4])


def test_a_wall_face_on_firered_s_slate_keeps_its_grey():
    """BUG-5e1a7c4c, rule W3: a wall face whose rock cell FireRed draws slate is laid in the twin material; the tops stay."""
    zone = _cave('.....', '.#.#.', '.....')
    shapes = made_ground.faces(zone, {'r': 1.0}, ROW)
    wear = dict(WEAR)
    for role in shapes:
        wear.setdefault(role, (0, None, 1.0))
    donor = dict(textures=[], materials=[dict(name='wall', maps=[]), dict(name='wall_slate', maps=[])])
    model = made_ground.model_of(shapes, wear, donor)
    for slate, want in (({(1, 1)}, {1}), (set(), {0})):
        got = make_zone.on_slate(model, {0: 1}, slate)
        upright, level = {1: set(), 3: set()}, set()
        for mesh, poly, face, middle, _, _, (a, b, c), _ in make_zone.made_edges.faced(got, lambda bone, p, normal=False: list(p) if normal else [v / made_ground.UNITS for v in p], ''):
            material = got['meshes'][mesh]['polys'][poly]['material']
            high = max(p[1] for p in (a, b, c)) - min(p[1] for p in (a, b, c))
            if high > 0.01:
                upright[1 if middle[0] < 2.5 else 3].add(material)
            else:
                level.add(material)
        assert upright[1] == want and upright[3] == {0}, (slate, upright)
        assert level == {0}, level
