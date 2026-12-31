"""BUG-5e1a7c5d, design fourth-wall A: a room of Let's Go's gets the side it lacks, from its own side wall. Made-up models."""
import json

import fourth_wall
import make_zone

# a floor of 5 by 4 cells (columns 1..5, rows 1..4), a north wall, side walls 0.5 thick that end a cell short of the floor, a black sheet
CELLS = ['#######', '#.....#', '#.....#', '#.....#', '#.....#']
ROWS = [dict(z=4.0, to=1.0, top=2.0, taken=[], **{'from': 0.5}), dict(z=4.0, to=6.5, top=2.0, taken=[], **{'from': 6.0})]


def _quad(corners, normal):
    four = [dict(POSITION=c, NORMAL=normal, TEXCOORD_0=(0.0, 0.0)) for c in corners]
    return [[four[0], four[1], four[2]], [four[0], four[2], four[3]]]


def _model(south_of=()):
    """A glb of those parts, as the maker writes one; `south_of`: further quads."""
    side = lambda x, look: _quad([(x, 0, 4), (x, 0, 1), (x, 2, 1), (x, 2, 4)] if look > 0 else [(x, 0, 1), (x, 0, 4), (x, 2, 4), (x, 2, 1)], (look, 0, 0))
    rail = lambda x0, x1, look: _quad([(x0, 2.0, 4), (x1, 2.0, 4), (x1, 2.0, 1), (x0, 2.0, 1)], (0, 1, 0))
    parts = [('floor01', _quad([(1, 0, 4), (6, 0, 4), (6, 0, 1), (1, 0, 1)], (0, 1, 0))),
             ('wall01', side(1.0, 1) + side(6.0, -1) + _quad([(1, 0, 1), (6, 0, 1), (6, 2, 1), (1, 2, 1)], (0, 0, 1))),
             ('wood01', rail(0.5, 1.0, 1) + rail(6.0, 6.5, -1)),
             ('bm_combg01_01', _quad([(-5, 2.0, 1), (0.5, 2.0, 1), (0.5, 2.0, -5), (-5, 2.0, -5)], (0, 1, 0)))] + list(south_of)
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[])], nodes=[], meshes=[], materials=[], accessors=[], bufferViews=[])
    binary = bytearray()
    for name, tris in parts:
        j['materials'].append(dict(name=name))
        verts = [c for t in tris for c in t]
        attributes = {}
        import struct
        for key, width in (('POSITION', 3), ('NORMAL', 3), ('TEXCOORD_0', 2), (None, 1)):
            rows = [[float(v) for v in c[key]] for c in verts] if key else [[i] for i in range(len(verts))]
            data = struct.pack('<%d%s' % (len(rows) * width, 'f' if key else 'I'), *[v for r in rows for v in r])
            j['bufferViews'].append(dict(buffer=0, byteOffset=len(binary), byteLength=len(data)))
            binary += data
            j['accessors'].append(dict(bufferView=len(j['bufferViews']) - 1, componentType=5126 if key else 5125, count=len(rows), type={1: 'SCALAR', 2: 'VEC2', 3: 'VEC3'}[width]))
            attributes[key] = len(j['accessors']) - 1
        indices = attributes.pop(None)
        j['meshes'].append(dict(primitives=[dict(attributes=attributes, indices=indices, material=len(j['materials']) - 1)]))
        j['nodes'].append(dict(mesh=len(j['meshes']) - 1))
        j['scenes'][0]['nodes'].append(len(j['nodes']) - 1)
    return fourth_wall.write(j, binary)


def _zone(cells=CELLS, doors=(), **more):
    return dict(zone='z', kind='room', width=7, height=len(cells), cells=cells, wall_faces=ROWS, doors=[dict(id='d', cells=[list(c) for c in doors], dir='south')] if doors else [], **more)


def _faces(data):
    j, binary = fourth_wall.read(data)
    names = [m['name'] for m in j['materials']]
    return [(names[m], [c['POSITION'] for c in t], t[0]['NORMAL']) for m, t in fourth_wall.triangles(j, binary)]


def _fourth(data):
    return [f for f in _faces(data) if f[0].endswith('_fourthwall')]


def test_a_made_up_let_s_go_room_gets_a_south_wall_of_its_own_side_wall():
    got = _fourth(fourth_wall.add(_model(), _zone()))
    south = [(n, p) for n, p, normal in got if normal[2] < -0.9 and all(abs(c[2] - 5.0) < 1e-4 for c in p)]
    assert south and {n for n, _ in south} == {'wall01_fourthwall'}
    assert min(c[0] for _, p in south for c in p) == 1.0 and max(c[0] for _, p in south for c in p) == 6.0, 'the whole width'
    assert max(c[1] for _, p in south for c in p) == 2.0, 'as high as the side wall'
    assert any(n == 'wood01_fourthwall' and all(c[2] >= 5 - 1e-4 for c in p) for n, p, _ in got), 'its rail with it'
    assert not [f for f in got if f[2][2] > 0.5], 'no face of it looks south'
    for x, way in ((1.0, 1), (6.0, -1)):      # the side walls stop at 4 and are carried on to the wall at 5
        carried = [p for _, p, normal in got if normal[0] == way and all(abs(c[0] - x) < 1e-4 for c in p)]
        assert carried and min(c[2] for p in carried for c in p) == 4.0 and max(c[2] for p in carried for c in p) == 5.0
    black = [p for n, p, normal in got if n == 'bm_combg01_01_fourthwall' and normal[1] > 0.9]
    assert max(c[2] for p in black for c in p) == 27.0 and {c[1] for p in black for c in p} == {2.0}
    assert min(c[0] for p in black for c in p) == -21.0 and max(c[0] for p in black for c in p) == 28.0


def test_a_length_of_the_side_wall_with_its_rail_alone_is_no_stretch():
    short = [('wood02', _quad([(1.0, 2.0, 1), (1.0, 2.0, 0), (1.0, 2.4, 0), (1.0, 2.4, 1)], (1, 0, 0)))]
    got = _fourth(fourth_wall.add(_model(short), _zone()))
    assert any(n == 'wall01_fourthwall' for n, _, normal in got if normal[2] < -0.9)


def test_the_way_out_is_open_to_door_height_and_dark_behind():
    got = _fourth(fourth_wall.add(_model(), _zone(doors=[(2, 4), (3, 4)])))
    south = [p for n, p, normal in got if n == 'wall01_fourthwall' and normal[2] < -0.9]
    for p in south:
        if min(c[0] for c in p) >= 2 - 1e-4 and max(c[0] for c in p) <= 4 + 1e-4:
            assert min(c[1] for c in p) >= 1.48 - 1e-4, p
    assert any(min(c[0] for c in p) >= 2 and max(c[0] for c in p) <= 4 for p in south), 'the wall goes on above'
    dark = [(p, normal) for n, p, normal in got if n == 'bm_combg01_01_fourthwall' and max(c[1] for c in p) <= 1.48 + 1e-4]
    assert len(dark) == 16 - 4      # a back and a top for each of the two cells, one cheek each side: six quads
    assert {(n[0], n[1], n[2]) for _, n in dark} == {(0, 0, -1), (0, -1, 0), (1, 0, 0), (-1, 0, 0)}
    assert max(c[2] for p, _ in dark for c in p) == 6.0


def test_everything_the_room_had_is_still_there_and_the_maker_s_rules_do_not_see_the_wall():
    before = _model()
    after = fourth_wall.add(before, _zone())
    assert [f for f in _faces(after) if not f[0].endswith('_fourthwall')] == _faces(before)
    assert list(make_zone.made_triangles(after)) == list(make_zone.made_triangles(before))


def test_no_fourth_wall_under_the_sky_or_where_the_south_is_water_or_out_of_doors():
    data = _model()
    assert fourth_wall.add(data, _zone(sky=True)) == data
    assert fourth_wall.add(data, _zone(cells=CELLS[:4] + ['#~~~~~#'])) == data
    assert fourth_wall.add(data, dict(_zone(), kind='town')) == data



def test_a_room_whose_zone_file_names_no_side_wall_s_end_reads_the_wall_from_its_model():
    got = _fourth(fourth_wall.add(_model(), dict(_zone(), wall_faces=[])))
    south = [p for n, p, normal in got if normal[2] < -0.9 and n == 'wall01_fourthwall']
    assert south and max(c[1] for p in south for c in p) == 2.0 and min(c[0] for p in south for c in p) == 1.0
