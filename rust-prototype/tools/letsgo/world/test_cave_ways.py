"""A way out of a cave room shows: a north, west or east way as a round gap in the wall going dark (design cave-way-out-anew, D-2321),
and a south way as a strip of light on the floor. All places made up."""
import json
import math
import os
import struct
import tempfile

import pytest

import made_gates
import made_ground
import make_zone
from world import made_edges
from test_make_zone import folder, mouth


class Pieces:
    def doorway(self, black=False, dim=1.0):
        self.asked = getattr(self, 'asked', []) + [(black, dim)]
        return ('pieces/dark.glb' if black else 'pieces/tunnel.glb', set(), 0.0)

    def by_rule(self, kind):
        return ('pieces/%s.glb' % kind, set(), 0, True)


def room():
    rows = ['##########', '#........#', '#........#', '##########']
    doors = [dict(id='made_up:door:%d' % n, cells=[cell], dir=way, to='made_up') for n, (cell, way) in
             enumerate((([1, 2], 'west'), ([8, 2], 'east'), ([4, 2], 'south')))]
    return dict(zone='made_up', kind='cave', width=10, height=4, cells=rows, doors=doors)


def test_a_south_way_wears_let_s_go_s_light_lying_on_its_floor_and_nothing_hangs():
    """BUG-5e1a7c4c: Let's Go's way out is a pale light on the floor, soft at its inner side, under RED's feet; our plate hung before his legs."""
    class Sheets(Pieces):
        low = {'pieces/sheet.glb': 0.005}
        def way_sheet(self):
            return 'pieces/sheet.glb', {'pieces/sheet.png'}, 5.0, 3.0
    zone = room()
    zone['heights'] = [[50] * 10 for _ in range(4)]
    assert make_zone.way_lights(zone) == [[4, 3, 'way_light']]
    rows, files = make_zone.way_sheets(zone, Sheets())
    # its north edge one cell north of the way's cell (4, 2), on that cell's floor, as wide as the way
    assert rows == [dict(model='pieces/sheet.glb', at=[4.5, 0.505, 2.5], turn=0, scale=[0.2, 1, 1])], rows
    assert files == {'pieces/sheet.glb', 'pieces/sheet.png'}
    zone['doors'][2]['cells'] = [[4, 2], [5, 2]]
    (row,), _ = make_zone.way_sheets(zone, Sheets())
    assert row['at'][0] == 5.0 and row['scale'][0] == 0.4, 'one sheet for the whole way: %s' % row
    assert not made_gates.parts.__code__.co_consts.count('way_light'), 'no plate of ours is left to stand or hang'


def test_a_south_way_s_light_stands_nowhere_and_fills_the_way_from_side_to_side(tmp_path, monkeypatch):
    """BUG-5e1a7c4c: the sheet was pressed into the way's cell with its climbing faces, which stood one cell high on the flat floor."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'r004d0101.json').write_text(json.dumps(dict(source={'pack': 'x'})))
    tex = folder(tmp_path / 'tex', light=(255, 235, 214, 255))
    model, settings = mouth()
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: (model, settings, tex))
    pieces = make_zone.Pieces('', str(tmp_path), str(tmp_path))
    zone = room()
    zone['heights'] = [[50] * 10 for _ in range(4)]
    for cells, west, east in (([[4, 2]], 4.0, 5.0), ([[4, 2], [5, 2]], 4.0, 6.0)):
        zone['doors'][2]['cells'] = cells
        (row,), _ = make_zone.way_sheets(zone, pieces)
        stood = [[v * s + a for v, s, a in zip(c, row['scale'], row['at'])] for t in pieces.triangles(row['model']) if len(t) for c in t.reshape(-1, 3)]
        assert max(c[1] for c in stood) <= 0.52, 'nothing stands up over the floor'
        assert (min(c[0] for c in stood), max(c[0] for c in stood)) == pytest.approx((west, east), abs=0.01)
        assert min(c[2] for c in stood) == pytest.approx(1.0, abs=0.01), 'its inner rim two cells north of the wall\'s cell'


def tipped_mouth():
    """mouth(), with two flat points at its inner end as Let's Go's own sheet has them, stood away from the model's origin by its bone."""
    model, settings = mouth()
    tips = [((0, 0.5, 0), (-100, 0.5, 50), (0, 0.5, 50)), ((200, 0.5, 0), (300, 0.5, 50), (200, 0.5, 50))]
    rock = model['meshes'][0]
    rock['data'] += b''.join(struct.pack('<3f2f', *c, 0.25, 0.75) for tri in tips for c in tri)
    rock['polys'][0]['faces'] = list(range(18))
    model['bones'] = [dict(model['bones'][0], trans=(1650, 0, 3750))]
    return model, settings


def test_a_south_way_s_light_is_no_wider_than_its_way(tmp_path, monkeypatch):
    """BUG-5e1a7c4c, rule L5: the points Let's Go runs out beside the mouth lay past the way's sides as barbs."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'r004d0101.json').write_text(json.dumps(dict(source={'pack': 'x'})))
    tex = folder(tmp_path / 'tex', light=(255, 235, 214, 255))
    model, settings = tipped_mouth()
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: (model, settings, tex))
    pieces = make_zone.Pieces('', str(tmp_path), str(tmp_path))
    assert pieces.way_sheet()[2:] == (2.0, 2.0)
    zone = room()
    zone['heights'] = [[50] * 10 for _ in range(4)]
    for cells, west, east in (([[4, 2]], 4.0, 5.0), ([[4, 2], [5, 2]], 4.0, 6.0)):
        zone['doors'][2]['cells'] = cells
        (row,), _ = make_zone.way_sheets(zone, pieces)
        stood = [[v * s + a for v, s, a in zip(c, row['scale'], row['at'])] for t in pieces.triangles(row['model']) if len(t) for c in t.reshape(-1, 3)]
        assert (min(c[0] for c in stood), max(c[0] for c in stood)) == pytest.approx((west, east), abs=0.01)
        assert max(c[1] for c in stood) <= 0.52
        assert min(c[2] for c in stood) == pytest.approx(1.0, abs=0.01)


@pytest.mark.skipif(not os.environ.get('FIRERED_LG_ROMFS'), reason="Let's Go's own files")
def test_mt_moon_s_way_light_cut_flat_is_its_floor_soft_at_its_inner_rim():
    """BUG-5e1a7c4c: the real sheet. 30 of its 220 faces are floor; its inner rim is clear, so the light fades into the floor."""
    with tempfile.TemporaryDirectory() as tmp:
        os.makedirs(os.path.join(tmp, 'zones'))
        with open(os.path.join(tmp, 'zones', 'r004d0101.json'), 'w', encoding='utf-8') as f:
            json.dump(dict(source=dict(pack='r004d01/r004d0101_00')), f)
        pieces = make_zone.Pieces(os.environ['FIRERED_LG_ROMFS'], tmp, tmp)
        uri, _, wide, deep = pieces.way_sheet()
        corners = [c for t in pieces.triangles(uri) if len(t) for c in t.reshape(-1, 3).tolist()]
        across = [c[0] for c in corners]
        middle = (max(across) + min(across)) / 2
        assert max(abs(x - middle) for x in across) <= wide / 2 + 0.001 and max(across) - min(across) >= wide - 0.001
        assert max(c[1] for c in corners) - min(c[1] for c in corners) <= 0.001
        assert (wide, deep) == (pytest.approx(2.748, abs=0.005), pytest.approx(2.549, abs=0.005))
        with open(os.path.join(tmp, uri), 'rb') as f:
            glb = f.read()
        head = struct.unpack_from('<I', glb, 12)[0]
        said, body = json.loads(glb[20:20 + head]), glb[20 + head + 8:]
        rim = []
        for mesh in said['meshes']:
            for prim in mesh['primitives']:
                at, colour = (said['accessors'][prim['attributes'][k]] for k in ('POSITION', 'COLOR_0'))
                def read(acc, k):
                    view = said['bufferViews'][acc['bufferView']]
                    size, form, over = {5126: (4, 'f', 1.0), 5121: (1, 'B', 255.0), 5123: (2, 'H', 65535.0)}[acc['componentType']]
                    n = {'VEC3': 3, 'VEC4': 4}[acc['type']]
                    step = view.get('byteStride') or size * n
                    start = view.get('byteOffset', 0) + acc.get('byteOffset', 0) + k * step
                    return [v / over for v in struct.unpack_from('<%d%s' % (n, form), body, start)]
                for k in range(at['count']):
                    rim.append((read(at, k)[2], read(colour, k)[3]))
        inner = min(z for z, _ in rim)
        assert [a for z, a in rim if z - inner < 1e-3] and max(a for z, a in rim if z - inner < 1e-3) <= 0.01


def test_a_cave_way_with_firereds_stair_beyond_it_keeps_the_stair():
    zone = room()
    zone['floor'] = ['          ', '          ', 's         ', '          ']
    zone['floor_kinds'] = {'s': 'stairs'}
    rows, _, _ = make_zone.buildings(zone, {}, Pieces())
    assert not any(r.get('way') == 'made_up:door:0' for r in rows)


def test_every_picture_a_pale_rock_wears_is_one_the_skin_paints():
    """BUG-5e1a7c4c: the boulders of the cave's donor wear cliff002, the rocks in a line cliff001: unpainted, a white rock stood navy."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        skins = json.load(f)['skins']
    painted = lambda skin: {over for row in skins[skin] if row['picture'] == 'cliff01_01_area03' for over in row['over']}
    rocks = {'cliff002_%02d_t004d01' % n for n in (1, 2, 3, 4)}
    worn = {'cliff001_%02d_t004d01' % n for n in (1, 2, 3)} | rocks
    assert worn <= painted('pale'), sorted(worn - painted('pale'))
    assert rocks == painted('white'), 'the boulders\' pictures and no wall\'s'


# ---- the way out as a round gap in the wall (BUG-5e1a7c82, design cave-way-out-anew: the owner's "The cave exit looks terrible") ----

ROW = lambda role: 'cave'
UP = {'r': 1.0}


class NoDoorway:
    """Pieces that fail the test if a cave asks for Let's Go's doorway."""
    def doorway(self, black=False, dim=1.0):
        raise AssertionError('a cave way out asks for no doorway piece')

    def by_rule(self, kind):
        return ('pieces/%s.glb' % kind, set(), 0, True)


def field(rows, doors, heights=None):
    cells = [r.replace('D', '.') for r in rows]
    return dict(zone='z', kind='cave', width=len(cells[0]), height=len(cells), cells=cells,
                walls=[''.join('r' if c == '#' else ' ' for c in r) for r in cells],
                floor=[''.join('c' if c == '.' else ' ' for c in r) for r in cells], floor_kinds={'c': 'cave'},
                heights=heights or [[0] * len(r) for r in cells],
                doors=[dict(dict(id='z:door:%d' % n, cells=[list(cell)], to='z2'), **more) for n, (cell, more) in enumerate(doors)])


NORTH = ((5, 2), dict(dir=None, face='north'))
EAST = ((7, 5), dict(dir='east'))
SOUTH = ((5, 7), dict(dir='south'))


def room_field():
    """A floor five cells square in rock three thick; a door north in its own notch, one on the east edge's column, one south."""
    rows = ['###########', '###########', '#####.#####', '###.....###', '###.....###', '###.....###', '###.....###', '###.....###',
            '###########', '###########', '###########']
    return field(rows, [NORTH, EAST, SOUTH])


def step_field():
    """The north door's floor half a course up, rock of three courses two cells behind it."""
    zone = room_field()
    zone['doors'] = zone['doors'][:1]
    for x, z in ((4, 2), (5, 2), (6, 2), (5, 3), (4, 3), (6, 3)):
        zone['heights'][z][x] = 50
    zone['heights'][0] = [200] * 11
    return zone


def made(zone):
    """(the zone as cave_ways leaves it, the same as the made ground takes it)."""
    rows, files, taken = make_zone.cave_ways(zone, NoDoorway())
    assert rows == [] and not files
    return zone, made_ground.laid(zone, taken)


def test_a_dark_way_asks_no_doorway_and_leaves_no_mouth():
    zone, _ = made(room_field())
    assert not {'mouth_boxes', 'mouth_darks', 'mound_doors', 'side_mouths'} & set(zone)
    assert [n[:5] for n in zone['notches']] == [[5, 2, 0, -1, 'z:door:0'], [8, 5, 1, 0, 'z:door:1']]
    assert zone['cells'][5][8] == '#', 'no walked cell changes'
    again = json.dumps(zone, sort_keys=True)
    make_zone.cave_ways(zone, NoDoorway())
    assert json.dumps(zone, sort_keys=True) == again, 'the maker run over its own zone file adds nothing'


@pytest.mark.parametrize('build', [room_field, step_field])
def test_the_rock_round_a_way_only_comes_down_to_one_level(build):
    zone, laid = made(build())
    plain = dict(laid, notches=[])
    was, now = made_ground.surface(plain, UP), made_ground.surface(laid, UP)
    for nx, nz, dx, dz, way, *_ in zone['notches']:
        px, pz = -dz, dx
        side = lambda s: (nx + px * s, nz + pz * s)
        high = min(was[2 * u, 2 * v][0] for u, v in (side(1), side(-1)))
        for a in range(-2, 3):
            for b in range(3):
                u, v = nx + px * a + dx * b, nz + pz * a + dz * b
                if (a, b) == (0, 0) or not (0 <= v < len(zone['cells']) and 0 <= u < len(zone['cells'][0])) or zone['cells'][v][u] != '#':
                    continue
                for q in ((2 * u + i, 2 * v + j) for i in (0, 1) for j in (0, 1)):
                    assert now[q][0] <= was[q][0] + 1e-6 and now[q][0] <= high + 1e-6, (way, u, v, was[q], now[q], high)


def test_a_three_course_rock_behind_a_north_way_comes_down():
    zone, laid = made(step_field())
    was, now = made_ground.surface(dict(laid, notches=[]), UP), made_ground.surface(laid, UP)
    assert was[10, 0][0] >= 3.0 and now[10, 0][0] < was[10, 0][0], (was[10, 0], now[10, 0])


def test_a_side_way_s_notch_is_floor_and_no_walked_face_changes():
    zone, laid = made(room_field())
    plain = made_ground.laid(dict(zone, notches=[], gate_floors=[]))
    now, was = made_ground.faces(laid, UP, ROW), made_ground.faces(plain, UP, ROW)

    def flats(shapes, x, z):
        return sorted((role, tuple(q)) for role, quads in shapes.items() if not role.startswith('course') for q in quads
                      if role != 'lid' and all(abs(p[1]) < 1e-6 for p in q) and x <= sum(p[0] for p in q) / 4 <= x + 1 and z <= sum(p[2] for p in q) / 4 <= z + 1)
    assert flats(now, 8, 5) and not flats(was, 8, 5), 'the notch cell is floor at the door\'s height'
    for z, row in enumerate(zone['cells']):
        for x, c in enumerate(row):
            if c == '.' and (x, z) not in ((5, 2), (7, 5)):
                assert flats(now, x, z) == flats(was, x, z), (x, z)


def sides_near(shapes, box):
    """The coursed sides with their foot's two ends in `box` (x0, z0, x1, z1)."""
    return [(left, right) for left, right in shapes['course_cave']
            if all(box[0] - 1e-6 <= p[0] <= box[2] + 1e-6 and box[1] - 1e-6 <= p[2] <= box[3] + 1e-6 for p in (left[0], right[0]))]


def test_a_north_way_s_walls_lean_like_every_wall():
    zone, laid = made(room_field())
    shapes = made_ground.faces(laid, UP, ROW)
    # the notch's west side, the line x = 5 from z 2 to 3
    crest = [p for left, right in shapes['course_cave'] for line in (left, right)
             for p in (line[-1],) if abs(line[0][0] - 5.0) < 1e-6 and 2.0 - 1e-6 <= line[0][2] <= 3.0 + 1e-6]
    assert crest and min(p[0] for p in crest) <= 5.0 - made_ground.LEAN + 1e-3, crest


@pytest.mark.parametrize('centre, box', [((5, 2), (4.5, 1.5, 5.0, 2.0)), ((6, 2), (6.0, 1.5, 6.5, 2.0)),
                                         ((9, 5), (9.0, 4.5, 9.5, 5.0)), ((9, 6), (9.0, 6.0, 9.5, 6.5))])
def test_a_way_s_back_turns_round(centre, box):
    """Both back corners of the notch, north and east: the crest runs half a cell about the foot's corner in four chords."""
    zone, laid = made(room_field())
    shapes = made_ground.faces(laid, UP, ROW)
    x, z = centre
    crest = made_ground.notch_top(laid, made_ground.surface(laid, UP), zone['notches'][z > 2])
    edges = set()
    for left, right in shapes['course_cave']:
        a, b = left[-1], right[-1]
        if a != b and abs(a[1] - crest) < 1e-6 and abs(b[1] - crest) < 1e-6 and all(box[0] - 1e-6 <= p[0] <= box[2] + 1e-6 and box[1] - 1e-6 <= p[2] <= box[3] + 1e-6 for p in (a, b)):
            edges.add(frozenset(((round(a[0], 4), round(a[2], 4)), (round(b[0], 4), round(b[2], 4)))))
    assert len(edges) == 4, (crest, sorted(map(sorted, edges)))
    assert all(abs(math.hypot(p[0] - x, p[1] - z) - 0.5) < 2e-4 for e in edges for p in e)


def ground_triangles(shapes):
    out = []
    for role, quads in shapes.items():
        for q in quads:
            if role.startswith('course'):
                left, right = q
                q = (left[0], right[0], right[-1], left[-1])
            out += [(q[0], q[1], q[2]), (q[0], q[2], q[3])] if len(q) == 4 else [tuple(q)]
    return [t for t in out if len(t) == 3]


def off(point, tri):
    """How far `point` lies from the plane of `tri` (0 for a degenerate one is never asked)."""
    a, b, c = tri
    u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
    n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
    length = math.sqrt(sum(k * k for k in n))
    return abs(sum(n[i] * (point[i] - a[i]) for i in range(3))) / length if length > 1e-9 else 9.0


@pytest.mark.parametrize('build', [room_field, step_field])
def test_the_dark_is_a_skin_on_the_notch_clear_at_its_edge_black_a_cell_in(build):
    zone, laid = made(build())
    triangles = ground_triangles(made_ground.faces(laid, UP, ROW))
    darks = make_zone.way_darks(laid, UP, triangles)
    assert [way for way, _ in darks] == [n[4] for n in zone['notches']], 'one a way'
    half = made_ground.surface(laid, UP)
    for (nx, nz, dx, dz, way, *_), (_, skin) in zip(zone['notches'], darks):
        px, pz = -dz, dx
        high = min(half[2 * (nx + px * s), 2 * (nz + pz * s)][0] for s in (1, -1))
        corners = [p for t in skin for p in t]
        assert corners
        for x, y, z, alpha in corners:
            t = (x - nx - 0.5) * dx + (z - nz - 0.5) * dz + 0.5
            s = (x - nx - 0.5) * px + (z - nz - 0.5) * pz
            assert -0.011 <= t <= 2.011 and abs(s) <= 1.511 and y < high, (way, x, y, z, high)
            assert abs(alpha - min(max(t, 0.0), 1.0) * min(max((1.5 - abs(s)) / 0.5, 0.0), 1.0)) <= 0.02, (way, t, s, alpha)
            assert min(off((x, y, z), tri) for tri in triangles) <= 0.0101, (way, x, y, z)
        assert min(a for *_, a in corners) <= 0.02 and max(a for *_, a in corners) >= 0.98
        assert any(abs(((x - nx - 0.5) * dx + (z - nz - 0.5) * dz + 0.5) - 1.0) < 0.02 for x, y, z, a in corners), 'cut where the black is full'
        floor = zone['heights'][nz - dz][nx - dx] / 100
        assert min(y for x, y, z, a in corners if abs(x - nx - 0.5) < 0.6 and abs(z - nz - 0.5) < 0.6) >= floor + 0.5 * make_zone.NOTCH_LIFT, 'the floor\'s skin lifted off it'


def test_the_dark_s_piece_is_blended_and_keeps_its_corners_alpha(tmp_path):
    """The file the game reads: one material, blended (not cut), black, its corners' alpha from clear to whole; the row says its way."""
    zone, laid = made(room_field())
    shapes = made_ground.faces(laid, UP, ROW)

    class Drawn:
        def triangles(self, model):
            return [ground_triangles(shapes)]
    rows = [dict(model='pieces/ground.glb', at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress=True)]
    out, files = make_zone.dark_pieces(str(tmp_path), zone, dict(ground=[]), {(8, 5)}, rows, Drawn())
    assert [r['way'] for r in out] == ['z:door:0', 'z:door:1'] and all(r['model'] in files for r in out)
    with open(os.path.join(str(tmp_path), out[0]['model']), 'rb') as f:
        glb = f.read()
    head = struct.unpack_from('<I', glb, 12)[0]
    said, body = json.loads(glb[20:20 + head]), glb[20 + head + 8:]
    (material,) = said['materials']
    assert material['alphaMode'] == 'BLEND', material
    alphas = []
    for mesh in said['meshes']:
        for prim in mesh['primitives']:
            acc = said['accessors'][prim['attributes']['COLOR_0']]
            view = said['bufferViews'][acc['bufferView']]
            size, form, over = {5126: (4, 'f', 1.0), 5121: (1, 'B', 255.0), 5123: (2, 'H', 65535.0)}[acc['componentType']]
            step = view.get('byteStride') or size * 4
            for k in range(acc['count']):
                r, g, b, a = [v / over for v in struct.unpack_from('<4' + form, body, view.get('byteOffset', 0) + acc.get('byteOffset', 0) + k * step)]
                assert max(r, g, b) <= 0.01
                alphas.append(a)
    assert min(alphas) <= 0.01 and max(alphas) >= 0.99


@pytest.mark.parametrize('build', [room_field, step_field])
def test_the_dark_s_skin_fades_out_sideways_and_parts_nowhere(build):
    """The second reader's two finds on the gap: the skin ended upright a cell beyond the gap while still dark at the crest (two seams),
    and each face lifted along its own normal left white pinholes where bent neighbours meet."""
    zone, laid = made(build())
    triangles = ground_triangles(made_ground.faces(laid, UP, ROW))
    half = made_ground.surface(laid, UP)
    for notch, (way, skin) in zip(zone['notches'], make_zone.way_darks(laid, UP, triangles)):
        nx, nz, dx, dz = notch[:4]
        high = made_ground.notch_top(laid, half, notch)
        into = lambda p: (p[0] - nx - 0.5) * dx + (p[2] - nz - 0.5) * dz + 0.5
        across = lambda p: (p[2] - nz - 0.5) * dx - (p[0] - nx - 0.5) * dz
        corners = [p for t in skin for p in t]
        assert all(p[3] <= 0.05 for p in corners if abs(across(p)) >= 1.45), (way, max(p[3] for p in corners if abs(across(p)) >= 1.45))
        shared = {tuple(round(float(v), 4) for v in p) for t in triangles for p in t}
        for v in shared:
            if not (0.05 < into(v) < 0.95 and abs(across(v)) < 1.4 and v[1] < high - 0.05):
                continue
            near = [p[:3] for p in corners if math.dist(p[:3], v) <= 0.0105]
            assert all(math.dist(a, near[0]) < 1e-5 for a in near), (way, v, near)
