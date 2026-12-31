"""A made cave's wall turns round (BUG-5e1a7c83, design/cave-round-edges-design-1231.md, rule R): made-up fields only."""
import json
import math

import pytest

import made_ground
import make_zone
import sinnoh_dress

ROW = lambda role: 'cave'
BLOCK = ('......', '.##...', '.##...', '......', '......')                                   # rock two cells square on a floor
ROOM = ('#######', '#######', '##...##', '##...##', '##...##', '#######', '#######')        # a floor three cells square in rock
STEPS = ('########', '########', '##....##', '###...##', '####..##', '########', '########')  # a wall that steps a cell at a time
THIN = ('.......', '.#####.', '.....#.', '.....#.', '.......')                              # walls one cell wide (rule T)
ICE = ('......', '.##...', '.##...', '......', '......')


def _cave(cells, floor=None, kinds=None):
    zone = dict(zone='z', kind='cave', width=len(cells[0]), height=len(cells), cells=list(cells),
                walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells])
    if floor:
        zone.update(floor=floor, floor_kinds=kinds)
    return zone


def _shapes(cells, **more):
    return made_ground.faces(_cave(cells, **more), {'r': 1.0}, ROW)


def _edges(shapes, y, box):
    """The level edges at height `y` of the coursed sides (a foot's or a crest's) with both ends inside `box` (x0, z0, x1, z1)."""
    out = set()
    for left, right in shapes['course_cave']:
        for a, b in ((left[0], right[0]), (left[-1], right[-1])):
            if a != b and abs(a[1] - y) < 1e-6 and abs(b[1] - y) < 1e-6 and all(box[0] - 1e-6 <= p[0] <= box[2] + 1e-6 and box[1] - 1e-6 <= p[2] <= box[3] + 1e-6 for p in (a, b)):
                out.add(frozenset(((round(a[0], 4), round(a[2], 4)), (round(b[0], 4), round(b[2], 4)))))
    return out


def _bends(edges):
    """The turn in degrees at every point two of `edges` meet in."""
    at = {}
    for e in edges:
        a, b = tuple(e)
        at.setdefault(a, []).append(b)
        at.setdefault(b, []).append(a)
    out = []
    for p, ends in at.items():
        if len(ends) == 2:
            u, v = [(q[0] - p[0], q[1] - p[1]) for q in ends]
            out.append(180 - math.degrees(math.acos(max(-1.0, min(1.0, (u[0] * v[0] + u[1] * v[1]) / (math.hypot(*u) * math.hypot(*v)))))))
    return out


@pytest.mark.parametrize('corner, centre', [((1, 1), (2, 2))])
def test_an_outer_turn_runs_its_foot_and_its_crest_round_one_centre(corner, centre):
    """The block's north-west corner cell (1, 1): its foot a circle of one cell about the cell's inner corner, its crest one of half a
    cell about the same point, four chords each; nothing of the wall is left on the old corner."""
    shapes = _shapes(BLOCK)
    box = (corner[0], corner[1], corner[0] + 1, corner[1] + 1)
    for y, r in ((0.0, 1.0), (1.0, 0.5)):
        edges = _edges(shapes, y, box)
        points = {p for e in edges for p in e}
        assert len(edges) == 4, (y, sorted(map(sorted, edges)))
        assert all(abs(math.hypot(p[0] - centre[0], p[1] - centre[1]) - r) < 2e-4 for p in points), (y, sorted(points))
        assert max(_bends(edges)) <= 22.5 + 0.1
    assert not any(tuple(p) == (float(corner[0]), 0.0, float(corner[1])) for left, right in shapes['course_cave'] for p in left + right)


def test_an_inner_turn_keeps_its_foot_s_corner_and_runs_its_crest_round_it():
    """The room's north-west inner turn: the foot's corner (2, 2) stays the floor's; the crest runs half a cell about it in four chords."""
    shapes = _shapes(ROOM)
    edges = _edges(shapes, 1.0, (1.5, 1.5, 2.0, 2.0))
    points = {p for e in edges for p in e}
    assert len(edges) == 4, sorted(map(sorted, edges))
    assert all(abs(math.hypot(p[0] - 2.0, p[1] - 2.0) - 0.5) < 2e-4 for p in points)
    assert max(_bends(edges)) <= 22.5 + 0.1
    feet = {(p[0], p[2]) for left, right in shapes['course_cave'] for p in (left[0], right[0]) if p[1] == 0.0}
    assert (2.0, 2.0) in feet


@pytest.mark.parametrize('cells', [BLOCK, ROOM, STEPS, THIN])
def test_the_ground_and_the_top_follow_the_turn_without_a_gap(cells):
    """Every edge inside the field is run once each way (an arc's chord by the same two points on both its sides)."""
    import collections
    shapes = _shapes(cells)
    tris = []
    for role, items in shapes.items():
        for it in items:
            if role.startswith(made_ground.COURSED):
                (a, b), (c, d) = it[0], it[1]
                tris += [(a, c, b), (b, c, d)]
            else:
                tris += [(it[0], it[1], it[2])] + ([(it[0], it[2], it[3])] if it[3] != it[2] else [])
    key = lambda p: (round(p[0], 3), round(p[1], 3), round(p[2], 3))
    count = collections.Counter()
    for t in tris:
        t = [key(p) for p in t]
        if len(set(t)) == 3:
            for p, q in zip(t, t[1:] + t[:1]):
                count[p, q] += 1
    # what is left when each edge has met its twin: only stretches of the lattice's own straight lines (a cell's side beside two half sides)
    alone = [(p, q) for (p, q), n in count.items() if n > count.get((q, p), 0)]
    on_lattice = lambda p, q: (p[0] == q[0] and (2 * p[0]) % 1 == 0) or (p[2] == q[2] and (2 * p[2]) % 1 == 0) or p[1] != q[1]
    inside = lambda p: 0 < p[0] < len(cells[0]) and 0 < p[2] < len(cells)
    assert not [(p, q) for p, q in alone if inside(p) and inside(q) and not on_lattice(p, q)]


@pytest.mark.parametrize('cells', [BLOCK, ROOM, STEPS, THIN])
def test_no_walked_cell_loses_ground_and_no_rock_stands_in_one(cells):
    """RED's feet never over an edge: each walked cell is one whole level cell of ground, and no point of a wall's side lies inside it."""
    shapes = _shapes(cells)
    walked = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '.']
    whole = {tuple(sorted((p[0], p[2]) for p in q)) for q in shapes['cave'] if len(set(q)) == 4}
    for x, z in walked:
        assert tuple(sorted(((x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z)))) in whole, (x, z)
        assert not [p for left, right in shapes['course_cave'] for p in left + right if x + 1e-6 < p[0] < x + 1 - 1e-6 and z + 1e-6 < p[2] < z + 1 - 1e-6]


def test_ice_beside_a_turn_keeps_its_square():
    """The ground laid between the old corner and the foot's arc is the place's plain floor where the walk round it is ice: the ice is
    its own cells and no more (its frost lies along their sides)."""
    floor = ['iiiiii'] + ['i' + 'c' * 5] * 4
    shapes = _shapes(ICE, floor=floor, kinds={'i': 'ice', 'c': 'cave'})
    assert all(len(set(q)) == 4 and all(p[0] % 1 == 0 and p[2] % 1 == 0 for p in q) for q in shapes['ice']) and len(shapes['ice']) == 10
    inside = lambda q: all(1 <= p[0] <= 2 and 1 <= p[2] <= 2 for p in q)
    assert sum(inside(q) for q in shapes['cave']) == made_ground.CHORDS      # the fan in the rock's own corner cell (1, 1)


def test_a_wall_one_cell_wide_keeps_its_level_top():
    """Rule T's top is not rule R's: every point of the thin walls' tops stands where the half-cell lattice and CAP put it."""
    tops = {(round(p[0], 4), round(p[2], 4)) for q in _shapes(THIN)['lid'] for p in q}
    cap = made_ground.CAP
    assert all(any(abs((2 * c) % 1 - d) < 1e-4 or abs((2 * c) % 1 - (1 - d)) < 1e-4 for d in (0.0, 2 * cap, 1 - 2 * cap)) for p in tops for c in p), sorted(tops)


def test_no_rock_of_the_dress_stands_on_an_outer_turn_s_corner_cell():
    """Step 4 (design 2.6): the middle of an outer turn's corner cell lies on the round slope, so a rock stood there hung in the air.
    A mass nine cells square in a ring of floor: the four corners of its highest course have lower ground on two sides that meet."""

    class Pieces:
        low = {}

        def boulder(self, source, n, skin=None, small=False):
            return 'pieces/b.glb', set(), 2.0, False

        def part(self, source, name):
            return 'pieces/b.glb', set(), 2.0, False
    zone = dict(zone='z', kind='cave', cells=['.' * 11] + ['.' + '#' * 9 + '.'] * 9 + ['.' * 11])
    rows, _ = make_zone.top_rocks(zone, 'cave', Pieces(), {'r': 1.0}, set())
    cells = {(int(r['at'][0]), int(r['at'][2])) for r in rows}
    assert not cells & {(4, 4), (6, 4), (4, 6), (6, 6)} and {(3, 5), (5, 3)} <= cells, sorted(cells)


def test_the_second_dress_keeps_the_ground_at_a_round_turn(monkeypatch, tmp_path):
    """Step 5 (design 2.5): the ground laid between a turn's old corner and its arc lies in a shut cell whose middle no face covers, so
    the second dress laid from the plan left a hole there. It takes the first dress's own floor faces of the shut cells."""
    import numpy
    import unseen
    from test_sinnoh_dress import MESHES, piece
    zone = dict(zone='c', kind='cave', cells=['###', '#..', '#..'])
    corner = [(1.0, 0.0, 1.0), (0.9, 0.0, 1.0), (1.0, 0.0, 0.9)]      # in the shut cell (0, 0)
    walked = [(1.0, 0.0, 1.0), (1.0, 0.0, 2.0), (2.0, 0.0, 1.0)]
    listed = tmp_path / 'models' / 'c.letsgo.json'
    listed.parent.mkdir()
    listed.write_text(json.dumps(dict(pieces=[dict(model='pieces/floor.glb', at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor')])), encoding='utf-8')
    monkeypatch.setattr(unseen, 'parts', lambda path: [('m', numpy.array([corner, walked]))])
    monkeypatch.setattr(unseen, 'stood', lambda t, row: t)
    first = sinnoh_dress.outdoor_floor(str(tmp_path), 'c', zone)
    assert first == [corner], 'the shut cells\' faces alone: the walked ground is laid from the plan'
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    drawn = sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__, first=first)
    points = {(round(p[0], 3), round(p[2], 3)) for _, at, *_ in drawn for p in at}
    assert (0.9, 1.0) in points and (1.0, 0.9) in points, sorted(points)
