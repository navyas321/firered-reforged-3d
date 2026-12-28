"""Nothing of the made ground stands in a cave gate's own way through (BUG-5e1a7bc5): the piece has a tube 1.77 cells wide, and the rock of the
cells beside the door leaned into it in daylight. Made-up maps and a made-up gate piece with the real one's measured figures; all places made up."""
import os

import numpy as np
import pytest

import made_ground
import make_zone
import unseen
from test_gate_maps import FACE, Gates, face
from test_made_ground import HALF_ROWS, a_profile
from world import made_edges

FOOT, WEST, EAST, TALL, BACK, ARCH = 1.5, -1.385, 0.385, 1.79, -3.5, -1.25      # the real piece's own cells
DOOR = 5, FACE


def quad(a, b, c, d):
    return [(a, b, c), (a, c, d)]


def side(x, z0, z1, y0, y1):      # a wall that runs north to south
    return quad((x, y0, z0), (x, y0, z1), (x, y1, z1), (x, y1, z0))


def across(z, x0, x1, y0, y1):      # a wall that runs west to east
    return quad((x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z))


def level(y, x0, x1, z0, z1):
    return quad((x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1))


def gate_piece(size=1.0, ceiling=True):
    """[(n, 3, 3)], as Pieces.triangles gives them: the gate's inner walls, ceiling and back wall, its front with the hole in it, its outer
    walls, its lid and its two feet."""
    roof = FOOT + TALL
    t = side(WEST, BACK, ARCH, FOOT, roof) + side(EAST, BACK, ARCH, FOOT, roof) + across(BACK, WEST, EAST, FOOT, roof)
    t += level(roof, WEST, EAST, BACK, ARCH) if ceiling else []
    t += across(ARCH, -2.56, WEST, FOOT, FOOT + 2.17) + across(ARCH, EAST, 1.56, FOOT, FOOT + 2.17) + across(ARCH, WEST, EAST, roof, FOOT + 2.17)
    t += side(-2.56, -3.66, ARCH, FOOT, FOOT + 2.17) + side(1.56, -3.66, ARCH, FOOT, FOOT + 2.17)
    t += level(FOOT + 2.37, -2.66, 1.66, -3.66, -1.15) + level(FOOT + 2.17, -2.66, 1.66, -3.66, -1.15)
    for x0, x1 in ((-2.40, -1.75), (0.75, 1.45)):
        t += quad((x0, FOOT + 1.6, -1.18), (x1, FOOT + 1.6, -1.18), (x1, FOOT, 0.22), (x0, FOOT, 0.22))
    return [np.array(t, float) * size]


def seed():
    middle, _, high, far, near = make_zone.GATE_MOUTH
    return middle, high / 2, (far + near) / 2


class Made(Gates):
    def triangles(self, uri):
        return gate_piece() if uri == 'pieces/gate.glb' else []


@pytest.mark.parametrize('size', [1.0, 0.8, 0.7])
def test_a_gate_piece_says_its_own_way_through(size):
    got = make_zone.made_buildings.passage(gate_piece(size), seed())
    assert got == pytest.approx([v * size for v in (WEST, EAST, TALL, BACK, ARCH)], abs=0.01)


def test_a_piece_with_no_way_through_says_none():
    wall = [np.array(across(5.0, 3.9, 7.1, 0, 2), float)]
    assert make_zone.made_buildings.passage(wall, seed()) is None
    assert make_zone.made_buildings.passage(gate_piece(ceiling=False), seed()) is None
    assert make_zone.made_buildings.passage([], seed()) is None


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='no made world named')
def test_let_s_go_s_gate_holds_our_dark():
    path = os.path.join(os.environ['FIRERED_MADE_WORLD'], 'pieces', '14479144b790a4466be64612.glb')
    if not os.path.isfile(path):
        pytest.skip('the made world has no gate piece')
    west, east, tall, back, arch = make_zone.made_buildings.passage([t for _, t in unseen.parts(path)], seed())
    assert (west, east, tall, back, arch) == pytest.approx((WEST, EAST, TALL, BACK, ARCH), abs=0.02)
    _, wide, high, _, _ = make_zone.GATE_MOUTH
    assert 0 <= (east - west) - wide <= 0.05 and 0 <= tall - high <= 0.05


def stood(monkeypatch, size=1.0, south=0.0, above=50, pieces=None):
    """(zone, rows, taken) of a cave's gate in a made-up rock face, the gate made `size` and stood `south`."""
    monkeypatch.setattr(make_zone.made_buildings, 'fit', lambda *a: (size, south))
    zone, zones = face({DOOR[0]: 'cave'}, above=above)
    zone['heights'][FACE - 1] = [31] * len(zone['cells'][0])      # the face's foot at the beach's height, the rock over it behind
    rows, _, taken = make_zone.buildings(zone, zones, pieces or Made(), log=lambda line: None)
    return zone, rows, taken


def box_of(size, south):
    """[x0, x1, y0, y1, z0, z1] of the way through, worked from the piece's figures: the tube's middle is the door cell's."""
    middle, at_z = DOOR[0] + 0.5, DOOR[1] + 0.5 + south
    half = (EAST - WEST) / 2 * size
    return [middle - half, middle + half, 0.31, 0.31 + TALL * size, at_z + BACK * size, at_z + ARCH * size]


@pytest.mark.parametrize('size,south', [(1.0, 0.0), (0.8, -0.1), (0.7, 0.85)])
def test_a_cave_gate_says_the_box_of_its_own_opening(monkeypatch, size, south):
    zone, rows, _ = stood(monkeypatch, size, south)
    assert zone['mouths'] == [[DOOR[0], DOOR[1]]]
    [box] = zone['mouth_boxes']
    assert box == pytest.approx(box_of(size, south), abs=0.01)
    gate = next(r for r in rows if r['model'] == 'pieces/gate.glb')
    assert box[0] - (gate['at'][0] - 2.56 * size) >= size and gate['at'][0] + 1.56 * size - box[1] >= size


def test_a_gate_with_no_triangles_to_read_keeps_the_hand_figures(monkeypatch):
    class Plain(Gates):
        triangles = None

    zone, rows, _ = stood(monkeypatch, pieces=type('Bare', (), {k: getattr(Gates, k) for k in ('building', 'doorway', 'piece')})())
    middle, wide, high, far, near = make_zone.GATE_MOUTH
    x = DOOR[0] + 0.5 + make_zone.GATE_EAST + middle
    assert zone['mouth_boxes'] == [pytest.approx([x - wide / 2, x + wide / 2, 0.31, 0.31 + high, DOOR[1] + 0.5 + far, DOOR[1] + 0.5 + near], abs=0.01)]


def points_of(model):
    return [f[6] for f in made_edges.faced(model, cells_of, '')]


def cells_of(bone, point, normal=False):
    return list(point) if normal else [v / made_ground.UNITS for v in point]


def area(tri):
    a, b, c = (np.array(p, float) for p in tri)
    return float(np.linalg.norm(np.cross(b - a, c - a))) / 2


def inside(tri, box):
    """The area of the triangle `tri` within the box, its own faces left out."""
    shape = [((0, 0, 0), tuple(p)) for p in tri]
    for axis, lo, hi in ((0, box[0], box[1]), (1, box[2], box[3]), (2, box[4], box[5])):
        shape = made_edges.halved(shape, axis, lo + 1e-3, True)
        shape = made_edges.halved(shape, axis, hi - 1e-3, False)
    return sum(area([p for _, p in t]) for t in made_edges.fanned(shape)) if shape else 0.0


def test_a_model_is_cut_by_a_box_and_keeps_the_rest():
    import struct

    def shape(*triangles):
        data = b''.join(struct.pack('<3f2f', p[0] * 100, p[1] * 100, p[2] * 100, p[0], p[2]) for t in triangles for p in t)
        return dict(polys=[dict(material=0, faces=list(range(3 * len(triangles))))], attrs=[dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)], data=data)

    box = [2.0, 4.0, 1.0, 3.0, 2.0, 5.0]
    within = ((2.5, 2.0, 3.0), (3.0, 2.0, 3.0), (3.0, 2.0, 4.0))
    outside = ((7.0, 2.0, 3.0), (8.0, 2.0, 3.0), (8.0, 2.0, 4.0))
    over = level(2.0, 1.0, 5.0, 1.0, 6.0)
    lean = ((1.5, 1.5, 3.0), (2.5, 2.5, 3.0), (2.5, 2.5, 4.0))
    floor = ((2.5, 1.0, 3.0), (3.0, 1.0, 3.0), (3.0, 1.0, 4.0))
    model = dict(materials=[dict(name='r')], meshes=[shape(within), shape(outside), shape(*over), shape(lean), shape(floor)],
                 groups=[dict(bone=0, mesh=i) for i in range(5)])
    got = made_edges.hollowed(model, cells_of, [box])
    faces = made_edges.faced(got, cells_of, '')
    of = lambda mesh: [f[6] for f in faces if f[0] == mesh]
    assert not of(0)
    assert [[list(p) for p in t] for t in of(1)] == [[list(p) for p in outside]] and [[list(p) for p in t] for t in of(4)] == [[list(p) for p in floor]]
    grown = [box[0] - 0.02, box[1] + 0.02, box[2] + 0.01, box[3] + 0.02, box[4] - 0.02, box[5]]
    assert of(2) and of(3) and all(inside(t, grown) < 1e-6 for t in of(2) + of(3))
    for mesh, was in ((2, over), (3, [lean])):
        lost = sum(inside(t, grown) for t in was)
        assert sum(area(t) for t in of(mesh)) == pytest.approx(sum(area(t) for t in was) - lost, abs=0.02)
    data = got['meshes'][2]['data']
    for x, y, z, u, v in struct.iter_unpack('<3f2f', bytes(data)):
        assert (u, v) == pytest.approx((x / 100, z / 100), abs=1e-4)
    far = dict(model, meshes=[shape(outside)], groups=[dict(bone=0, mesh=0)])
    assert made_edges.hollowed(far, cells_of, [box]) is far


MAPS = {      # (the rock over the beach in levels, size, south): Three Isle Port's shape, Sevault Canyon's, Mt. Ember (39,19)'s
    'beach_under_a_face': (50, 1.0, 0.0),
    'beach_under_high_rock': (250, 1.0, 0.0),
    'small_gate_stood_south': (50, 0.7, 0.85),
}


def ground(monkeypatch, name, cut=True):
    """(zone, box, the ground's models as model_of made them, as the maker writes them) of one of MAPS, made as the maker makes it."""
    above, size, south = MAPS[name]
    zone, _, taken = stood(monkeypatch, size, south, above)
    if not cut:
        zone = {k: v for k, v in zone.items() if k != 'mouth_boxes'}
    made, written = [], []
    real = made_ground.model_of
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda *a: made.append(real(*a)) or made[-1])
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: written.append(model) or ({}, set()))
    donor = (dict(textures=[], materials=[dict(name='cliff03')]), None, None)
    profiles = dict(whole=dict(a_profile(), material=0), half=dict(a_profile(*HALF_ROWS), material=0))
    banks = dict(wall=dict(a_profile(), material=0))
    wear = {role: (0, None, 1.0) for role in ('ground', 'sand', 'rock', 'wall', 'lid')}
    wear.update(course_bare=(0, profiles, 1.0), bank_bare=(0, banks, 1.0))
    cliffs = dict(bare=dict(whole=1, half=1, wall=1), sand=dict(wall=1))
    make_zone.ground_of_place('', zone, dict(ground=[(donor, wear)], cliffs=cliffs), under=taken)
    monkeypatch.setattr(make_zone.made_ground, 'model_of', real)
    return zone, box_of(size, south), [t for m in made for t in points_of(m)], [t for m in written for t in points_of(m)]


def over_floor(box):
    return box[:2] + [box[2] + 0.05] + box[3:]


@pytest.mark.parametrize('name', sorted(MAPS))
def test_nothing_of_the_ground_stands_in_a_cave_gate_s_opening(monkeypatch, name):
    _, box, _, got = ground(monkeypatch, name)
    assert sum(inside(t, over_floor(box)) for t in got) < 1e-4
    if name == 'beach_under_high_rock':
        above_it = [box[0], box[1], box[3] + 0.05, box[3] + 5, box[4], box[5]]
        assert sum(inside(t, above_it) for t in got) > 0.1, 'the rock passes over the lid'


def key(tri):
    return tuple(sorted(tuple(round(c, 3) for c in p) for p in tri))


def top_at(triangles, x, z):
    """The highest point of `triangles` over (x, z), None where none stands over it."""
    best = None
    for a, b, c in triangles:
        d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
        if abs(d) < 1e-9:
            continue
        u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d
        v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d
        if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6:
            y = u * a[1] + v * b[1] + (1 - u - v) * c[1]
            best = y if best is None else max(best, y)
    return best


@pytest.mark.parametrize('name', sorted(MAPS))
def test_the_rock_still_closes_round_a_cave_gate(monkeypatch, name):
    zone, box, was, got = ground(monkeypatch, name)
    grown = [box[0] - 0.02, box[1] + 0.02, box[2], box[3] + 0.02, box[4] - 0.02, box[5]]
    kept = {key(t) for t in got}
    near = [grown[0] - 0.002, grown[1] + 0.002, grown[2] - 0.002, grown[3] + 0.002, grown[4] - 0.002, grown[5] + 0.002]
    assert all(key(t) in kept for t in was if inside(t, near) == 0)
    _, size, south = MAPS[name]
    gate_x = DOOR[0] + 0.5 + make_zone.GATE_EAST * size
    west, east = gate_x - 2.56 * size, gate_x + 1.56 * size
    assert west < grown[0] and grown[1] < east
    for x in (west - 0.01, east + 0.01):
        for z in range(DOOR[1]):
            before, after = top_at(was, x, z + 0.5), top_at(got, x, z + 0.5)
            assert (before is None) == (after is None) and (before is None or after >= before - 1e-6), (x, z)


@pytest.mark.parametrize('name', sorted(MAPS))
def test_the_way_into_a_cave_gate_is_walked(monkeypatch, name):
    zone, box, _, got = ground(monkeypatch, name)
    x, z = DOOR[0] + 0.5, DOOR[1] + 0.5
    assert any(max(p[1] for p in t) - min(p[1] for p in t) < 1e-6 and abs(t[0][1] - 0.31) < 1e-4 and top_at([t], x, z) is not None for t in got)
    strip = [box[0], box[1], 0.33, 5.0, box[5] + 0.01, DOOR[1] + 1]
    assert sum(inside(t, strip) for t in got) < 1e-4


def six():
    return {(DOOR[0] + a, DOOR[1] - b) for a in (-1, 0, 1) for b in (1, 2)}


@pytest.mark.parametrize('size,south,more', [(1.0, 0.0, set()), (0.7, 0.85, {(DOOR[0] - 1, DOOR[1]), (DOOR[0] + 1, DOOR[1])})])
def test_no_row_of_ours_stands_in_an_opening_at_any_size(monkeypatch, size, south, more):
    zone, _, _ = stood(monkeypatch, size, south)
    assert made_ground.mouth_cells(zone) == six() | more
    assert made_ground.mouth_cells({k: v for k, v in zone.items() if k not in ('mouth_boxes', 'mouth_darks')}) == six()
