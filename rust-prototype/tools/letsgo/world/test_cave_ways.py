"""A way out of a cave room through its west, east or south side shows: a dark doorway in the rock at a side way, the rock cut there,
and a strip of light on the floor at a south way. All places made up."""
import json
import os
import struct
import tempfile

import pytest

import made_gates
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


def test_a_caves_side_ways_are_tunnels_in_the_rock():
    """BUG-5e1a7c82: LOST CAVE's side holes were our flat black square lying on the rock. They are Let's Go's doorway as the way up wears it:
    open to the room, its front half a cell behind the leaning face, the rock cut to it."""
    zone, pieces = room(), Pieces()
    rows, files, taken = make_zone.buildings(zone, {}, pieces)
    dark = {r['way']: r for r in rows if r['model'] == 'pieces/tunnel.glb'}
    assert set(dark) == {'made_up:door:0', 'made_up:door:1'} and set(pieces.asked) == {(False, make_zone.MOUTH_LIT)}
    turns = {side: turn for side, turn in made_edges.SIDES}
    west, east = dark['made_up:door:0'], dark['made_up:door:1']
    assert west['turn'] == turns[(1, 0)] and east['turn'] == turns[(-1, 0)], 'open to the room'
    # one rock cell each side (the room's edge): the dark reaches its far side and no further
    assert abs(west['at'][0] - 0.25) < 1e-3 and abs(east['at'][0] - 9.75) < 1e-3 and abs(east['scale'][2] * make_zone.DARK_DEEP - 0.5) < 1e-3
    assert zone['side_mouths'] == [[1, 2, -1], [8, 2, 1]] and 'mound_doors' not in zone
    boxes = [b for b in zone['mouth_boxes'] if b[0] >= 8]
    assert min(b[0] for b in boxes) == round(9 - make_zone.MOUTH_PROUD, 4) and max(b[1] for b in boxes) == 10.0
    deep = [b[5] - b[4] for b in sorted(boxes, key=lambda b: b[2])]
    assert deep[0] == 1.0 and deep == sorted(deep, reverse=True) and deep[-1] <= 0.6, ('an arch over the way', deep)
    assert not [r for r in rows if r['model'] == 'pieces/way_light.glb'], 'no light lies on the floor of a south way'


def test_a_side_tunnel_in_a_thick_wall_is_as_deep_as_let_s_go_s_piece():
    zone = dict(zone='z', kind='cave', cells=['#####', '...##', '#####'], doors=[dict(id='z:door:0', cells=[[2, 1]], dir='east', to='z2')])
    (row,), _, _ = make_zone.cave_ways(zone, Pieces())
    assert abs(row['scale'][2] - 1.0) < 1e-3 and abs(row['at'][0] - (3.5 + make_zone.DARK_DEEP / 2)) < 1e-3, row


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


def test_a_cave_s_way_up_is_cut_in_the_shape_of_an_arch():
    """BUG-5e1a7c82: the mouth in the rock is an arch, not the doorway's box seen from outside."""
    class Pieces:
        def doorway(self, black=False, dim=1.0):
            return 'dark', ['p'], -0.0
    zone = dict(zone='z', kind='cave', floor_kinds={'c': 'cave'}, floor=['ccc'] * 3, cells=['.#.', '...', '...'], heights=[[0] * 3 for _ in range(3)],
                doors=[dict(id='z:door:1', cells=[[1, 1]], dir=None, to='z2', face='north')])
    make_zone.cave_ways(zone, Pieces())
    boxes = sorted(zone['mouth_boxes'], key=lambda b: b[2])
    widths = [b[1] - b[0] for b in boxes]
    assert widths[0] == 1.0 and widths == sorted(widths, reverse=True) and widths[-1] <= 0.6, widths
    assert abs(max(b[3] for b in boxes) - make_zone.SLAB_TALL) < 1e-3 and all(abs((b[0] + b[1]) / 2 - 1.5) < 1e-3 for b in boxes)
    assert all(abs(a[3] - b[2]) < 1e-3 for a, b in zip(boxes, boxes[1:])), 'slice on slice'
    assert len(zone['mouth_darks']) == len(boxes)


def test_a_cave_s_dark_lies_behind_the_leaning_rock_face():
    """BUG-5e1a7c82, the first look: the dark's front stood on the door row's north edge, where the wall's face is only at the floor and
    leans back as it rises: the dark stood proud of the rock as a flat black slab, seen from above. Its front lies well inside; the rock is
    cut to the face. The second look: half a cell deep it still read as a card. It is as deep as Let's Go's piece where the wall holds it."""
    class Pieces:
        def doorway(self, black=False, dim=1.0):
            return 'dark', ['p'], -0.0
    for rows, z, deep in ((['.#.', '...', '...'], 1, 0.5), (['.#.', '.#.', '...'], 2, make_zone.DARK_DEEP)):
        zone = dict(zone='z', kind='cave', floor_kinds={'c': 'cave'}, floor=['ccc'] * 3, cells=rows, heights=[[0] * 3 for _ in range(3)],
                    doors=[dict(id='z:door:1', cells=[[1, z]], dir=None, to='z2', face='north')])
        row, = make_zone.cave_ways(zone, Pieces())[0]
        half = row['scale'][2] * make_zone.DARK_DEEP / 2
        front, back = row['at'][2] + half, row['at'][2] - half
        assert abs(front - (z - 0.5)) < 1e-3 and abs(front - back - deep) < 1e-3, (front, back)
        assert abs(min(b[4] for b in zone['mouth_boxes']) - back) < 1e-3, 'the rock is cut as far as the dark runs'
