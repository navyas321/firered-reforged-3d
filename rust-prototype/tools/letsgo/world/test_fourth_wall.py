"""BUG-5e1a7c5d, design fourth-wall A: a room of Let's Go's gets the side it lacks, from its own side wall. Made-up models."""
import json

import pytest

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
    return _write(parts)


def _write(parts):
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
    # (the way out stands open to a tenth under this wall's own 2.0, over RED's cap: test_door_clear.py; it was 1.48 and cut him)
    got = _fourth(fourth_wall.add(_model(), _zone(doors=[(2, 4), (3, 4)])))
    south = [p for n, p, normal in got if n == 'wall01_fourthwall' and normal[2] < -0.9]
    for p in south:
        if min(c[0] for c in p) >= 2 - 1e-4 and max(c[0] for c in p) <= 4 + 1e-4:
            assert min(c[1] for c in p) >= 1.48 - 1e-4, p
    assert any(min(c[0] for c in p) >= 2 and max(c[0] for c in p) <= 4 for p in south), 'the wall goes on above'
    dark = [(p, normal) for n, p, normal in got if n == 'bm_combg01_01_fourthwall' and max(c[1] for c in p) <= 1.9 + 1e-4]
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


# -- section 3.1: a room without a plain stretch of side wall
def _box(sides, extra=(), north=None, black=True):
    """A model of its own parts: floor, the given side walls [(name, quads)], a north wall (name, quads), further parts and a black sheet."""
    north = north or ('wall09', _quad([(1, 0, 1), (6, 0, 1), (6, 2, 1), (1, 2, 1)], (0, 0, 1)))
    parts = [('floor01', _quad([(1, 0, 4), (6, 0, 4), (6, 0, 1), (1, 0, 1)], (0, 1, 0))), north] + list(sides) + list(extra)
    if black:
        parts.append(('bm_combg01_01', _quad([(-5, 2.0, 1), (0.5, 2.0, 1), (0.5, 2.0, -5), (-5, 2.0, -5)], (0, 1, 0))))
    return _write(parts)


def _plane(x, look, low=0.0, top=2.0, south=4, north=1):
    """A face of a side wall at `x`, looking `look` along x."""
    ends = [(x, low, south), (x, low, north), (x, top, north), (x, top, south)]
    return _quad(ends if look > 0 else [ends[1], ends[0], ends[3], ends[2]], (look, 0, 0))


def _stands(x, look):
    """Tiers two cells deep against the back face at `x`."""
    out = _plane(x, look, top=2.5)
    for k in range(2):
        step, rise = x + look * k, 1.6 - k * 0.8
        out += _plane(step + look, look, low=rise - 0.8, top=rise)
        out += _quad([(step, rise, 4), (step + look, rise, 4), (step + look, rise, 1), (step, rise, 1)], (0, 1, 0))
    return out


def _sides(west, east):
    return [(west, _plane(1.0, 1)), (east, _plane(6.0, -1))]


def _south(got):
    return [(n, p) for n, p, normal in got if normal[2] < -0.9 and not n.startswith('bm_')]


def test_a_wall_is_known_by_its_shape_not_its_name():
    partition = [('wall_x', _plane(3.0, 1, top=1.8, south=3, north=2))]
    got = _fourth(fourth_wall.add(_box(_sides('entrance_x', 'entrance_x'), partition), _zone()))
    assert _south(got) and {n for n, _ in _south(got)} == {'entrance_x_fourthwall'}


def test_a_side_wall_s_south_end_is_the_model_s():
    rows = [dict(r, z=1.0) for r in ROWS]      # the file's row lies at the wall's north end
    got = _fourth(fourth_wall.add(_model(), dict(_zone(), wall_faces=rows)))
    assert _south(got)
    carried = [p for _, p, normal in got if normal[0] == 1 and all(abs(c[0] - 1.0) < 1e-4 for c in p)]
    assert carried and min(c[2] for p in carried for c in p) == 4.0 and max(c[2] for p in carried for c in p) == 5.0


def test_the_east_wall_is_taken_where_the_west_has_no_plain_cell():
    shelf = _plane(1.5, 1, top=0.8) + _quad([(1.0, 0.8, 4), (1.5, 0.8, 4), (1.5, 0.8, 1), (1.0, 0.8, 1)], (0, 1, 0))
    sides = [('wall01', _plane(1.0, 1, low=0.8)), ('shelf01', shelf), ('wall02', _plane(6.0, -1))]
    got = _fourth(fourth_wall.add(_box(sides), _zone()))
    assert _south(got) and {n for n, _ in _south(got)} == {'wall02_fourthwall'}


def test_a_room_with_stands_down_its_sides_takes_its_north_wall_s_plain_cell():
    band = _quad([(3, 0.5, 1.0), (4, 0.5, 1.0), (4, 1.5, 1.0), (3, 1.5, 1.0)], (0, 0, 1))
    north = ('wall09', _quad([(-1, 0, 1), (3, 0, 1), (3, 2, 1), (-1, 2, 1)], (0, 0, 1)) + _quad([(3, 1.5, 1), (4, 1.5, 1), (4, 2, 1), (3, 2, 1)], (0, 0, 1))
             + _quad([(3, 0, 1), (4, 0, 1), (4, 0.5, 1), (3, 0.5, 1)], (0, 0, 1)) + _quad([(4, 0, 1), (8, 0, 1), (8, 2, 1), (4, 2, 1)], (0, 0, 1)))
    sides = [('seat01', _stands(-1.0, 1)), ('seat02', _stands(8.0, -1))]
    got = _fourth(fourth_wall.add(_box(sides, [('window01', band)], north), _zone()))
    south = _south(got)
    assert south and {n for n, _ in south} == {'wall09_fourthwall'}
    assert min(c[0] for _, p in south for c in p) == -1.0 and max(c[0] for _, p in south for c in p) == 8.0, 'from back face to back face'
    assert not [f for f in got if f[2][2] > 0.5]


def _rock():
    """A north wall of rock, rough in depth and height along its run: no two lengths of it end alike."""
    zs, tops, out = [0.0, 0.9, 0.2, 0.6, 0.05, 0.75, 0.35, 0.95, 0.15, 0.5, 0.0], [2.4, 2.1, 2.45, 2.0, 2.3, 2.15, 2.5, 2.05, 2.35, 2.2, 2.4], []
    for i in range(10):
        x0, x1 = i * 0.7, (i + 1) * 0.7
        out += _quad([(x0, 0.3, zs[i]), (x1, 0.3, zs[i + 1]), (x1, tops[i + 1], zs[i + 1]), (x0, tops[i], zs[i])], (0, 0, 1))
    return 'wall09', out


def test_a_room_whose_only_wall_is_rough_rock_gets_that_wall_whole_turned_half_round():
    sides = [('seat01', _stands(-1.0, 1)), ('seat02', _stands(8.0, -1))]
    statue = [('stone01', _quad([(3, 0, 2.5), (4, 0, 2.5), (4, 1.6, 2.5), (3, 1.6, 2.5)], (0, 0, 1)))]
    data = _box(sides, statue, _rock())
    got = _fourth(fourth_wall.add(data, _zone()))
    rock = [p for n, p, _ in got if n == 'wall09_fourthwall' and max(c[2] for c in p) >= 5 - 1e-4]
    mine = [p for n, p, _ in _faces(data) if n == 'wall09']
    south = [p for p in rock if min(c[2] for c in p) >= 5 - 1e-4]
    front = max(c[2] for p in mine for c in p)
    turned = sorted(sorted((round(0 + 7 - c[0], 3), round(c[1], 3), round(5 + front - c[2], 3)) for c in p) for p in mine)
    assert len(south) >= len(mine) and all(t in [sorted(tuple(round(v, 3) for v in c) for c in p) for p in south] for t in turned)
    assert not [n for n, _, _ in got if n == 'stone01_fourthwall']
    way = _fourth(fourth_wall.add(data, _zone(doors=[(3, 4)])))
    for n, p, normal in way:
        if n == 'wall09_fourthwall' and min(c[0] for c in p) >= 3 - 1e-4 and max(c[0] for c in p) <= 4 + 1e-4 and min(c[2] for c in p) >= 5 - 1e-4:
            assert min(c[1] for c in p) >= 1.48 - 1e-4, p
    assert any(n == 'bm_combg01_01_fourthwall' and max(c[1] for c in p) <= fourth_wall.DOOR + 1e-4 for n, p, _ in way)      # (a taller wall: the whole DOOR)


def test_a_model_with_no_black_sheet_gets_no_wall():
    data = _box(_sides('wall01', 'wall02'), black=False)
    assert fourth_wall.add(data, _zone()) == data


def test_a_thing_hung_on_the_wall_is_not_laid_along_the_south():
    pot = [('pot01', _quad([(1.1, 1.0, 3.6), (1.1, 1.0, 3.4), (1.1, 1.4, 3.4), (1.1, 1.4, 3.6)], (1, 0, 0)))]
    got = _fourth(fourth_wall.add(_box(_sides('wall01', 'wall02'), pot), _zone()))
    assert _south(got) and {n for n, _ in _south(got)} == {'wall01_fourthwall'}


# -- BUG-5e1a7c5d, seen in twelve turned views: a black trench, a black slit at the corners, the picture started again at every cell

def test_the_wall_stands_on_the_low_wall_s_line_though_the_way_out_s_mat_sticks_out_a_row():
    cells = ['#######', '#.....#', '#.....#', '#.....#', '#.....#', '###..##']      # one way is listed, the mat is two cells wide
    got = _fourth(fourth_wall.add(_model(), _zone(cells=cells, doors=[(3, 5)])))
    south = [p for n, p, normal in got if n == 'wall01_fourthwall' and normal[2] < -0.9]
    assert {c[2] for p in south for c in p} == {5.0}, 'no floor of nothing between the low wall and the new one'
    for p in south:
        if min(c[0] for c in p) >= 3 - 1e-4 and max(c[0] for c in p) <= 5 + 1e-4:
            assert min(c[1] for c in p) >= 1.48 - 1e-4, 'both cells of the mat are open'
    dark = [p for n, p, normal in got if n == 'bm_combg01_01_fourthwall' and max(c[1] for c in p) <= 1.9 + 1e-4]
    assert dark and max(c[2] for p in dark for c in p) == 6.0 and min(c[0] for p in dark for c in p) == 3.0 and max(c[0] for p in dark for c in p) == 5.0


def test_a_floor_that_reaches_further_south_with_no_way_out_there_keeps_the_wall_past_it():
    cells = ['#######', '#.....#', '#.....#', '#.....#', '#.....#', '#..####']
    got = _fourth(fourth_wall.add(_model(), _zone(cells=cells)))
    assert {c[2] for n, p, normal in got if n == 'wall01_fourthwall' and normal[2] < -0.9 for c in p} == {6.0}


def test_the_wall_s_picture_runs_on_from_cell_to_cell():
    def run(x, look):
        out = _plane(x, look)
        for tri in out:
            for c in tri:
                c['TEXCOORD_0'] = (c['POSITION'][2] * 0.25, c['POSITION'][1])
        return out
    got_data = fourth_wall.add(_box([('wall01', run(1.0, 1)), ('wall02', run(6.0, -1))]), _zone())
    j, binary = fourth_wall.read(got_data)
    names = [m['name'] for m in j['materials']]
    south = [t for m, t in fourth_wall.triangles(j, binary) if names[m].endswith('_fourthwall') and not names[m].startswith('bm_') and t[0]['NORMAL'][2] < -0.9]
    for x in (2.0, 3.0, 4.0, 5.0):
        us = {round(c['TEXCOORD_0'][0], 4) for t in south for c in t if abs(c['POSITION'][0] - x) < 1e-4}
        assert len(us) == 1, (x, us)


def test_a_north_wall_taken_whole_reaches_both_side_walls_faces():
    sides = [('seat01', _stands(-1.0, 1)), ('seat02', _stands(8.0, -1))]
    got = _fourth(fourth_wall.add(_box(sides, [], _rock()), _zone()))
    rock = [p for n, p, _ in got if n == 'wall09_fourthwall' and min(c[2] for c in p) >= 5 - 1e-4]
    assert min(c[0] for p in rock for c in p) == -1.0 and max(c[0] for p in rock for c in p) == 8.0


def test_the_wall_goes_on_behind_the_furniture_at_the_floor_s_side():
    cells = ['#######', '#.....#', '#.....#', '##....#', '##....#']      # something stands on the floor's south west
    got = _fourth(fourth_wall.add(_model(), _zone(cells=cells)))
    south = [p for n, p, normal in got if n == 'wall01_fourthwall' and normal[2] < -0.9]
    assert {c[2] for p in south for c in p} == {5.0}, 'one wall on one line'
    assert min(c[0] for p in south for c in p) == 1.0 and max(c[0] for p in south for c in p) == 6.0


def test_where_the_room_itself_steps_back_the_wall_steps_with_it():
    cells = ['#######', '#.....#', '#.....#', '  ....#', '  ....#']      # nothing of the room lies south west
    got = _fourth(fourth_wall.add(_model(), _zone(cells=cells)))
    south = [p for n, p, normal in got if n == 'wall01_fourthwall' and normal[2] < -0.9]
    assert {c[2] for p in south for c in p} == {3.0, 5.0}


def test_a_part_cut_from_a_sheet_keeps_its_place_in_every_cell():
    """BUG-5e1a7c5d, the Centers' window frames: Let's Go's own read one short strip of the sheet, inside the picture's edges; run on from cell
    to cell like the wall's repeating picture they read the red and grey parts beside it."""
    def side(x, look):
        wall, frame = _plane(x, look, top=1.5), _plane(x, look, low=1.5)
        for tri in wall:
            for c in tri:
                c['TEXCOORD_0'] = (c['POSITION'][2] * 0.25, c['POSITION'][1])
        for tri in frame:
            for c in tri:
                c['TEXCOORD_0'] = (0.25 + (c['POSITION'][2] - 1) / 6, c['POSITION'][1])
        return wall, frame
    (wall1, frame1), (wall2, frame2) = side(1.0, 1), side(6.0, -1)
    j, binary = fourth_wall.read(fourth_wall.add(_box([('wall01', wall1), ('frame01', frame1), ('wall02', wall2), ('frame02', frame2)]), _zone()))
    names = [m['name'] for m in j['materials']]
    laid = [c['TEXCOORD_0'][0] for m, t in fourth_wall.triangles(j, binary) if names[m].startswith('frame') and names[m].endswith('_fourthwall') for c in t]
    assert laid and 0.25 - 1e-4 <= min(laid) and max(laid) <= 0.75 + 1e-4, (min(laid), max(laid))


def test_the_doorway_s_black_starts_at_the_wall_s_face_and_the_black_top_behind_the_cap():
    """BUG-5e1a7c5d, RED's HOME: the black sides stood out before the wall's face and behind its cut edge (a dotted pale line), and the
    black top lay 0.004 over the wooden cap, which showed through."""
    panel = [('wall01b', _quad([(0.95, 0.5, 4), (0.95, 0.5, 1), (0.95, 1.0, 1), (0.95, 1.0, 4)], (1, 0, 0)))]      # 0.05 behind the face
    got = _fourth(fourth_wall.add(_model(panel), _zone(doors=[(2, 4), (3, 4)])))
    black = [(p, n) for name, p, n in got if name.startswith('bm_')]
    sides = [p for p, n in black if abs(n[0]) > 0.9]
    assert sorted({round(c[0], 3) for p in sides for c in p}) == [2.004, 3.996], 'before the cut edge'
    # (the made-up wall's front is 5.0; the black began at its deepest face, 5.05, until the front's rule: test_fourth_wall_door_sides.py)
    assert min(c[2] for p in sides for c in p) == pytest.approx(5.0), 'from the wall\'s front'
    tops = [p for p, n in black if n[1] > 0.9]
    over_cap = [c[2] for p in tops if 1 - 1e-4 <= min(c[0] for c in p) and max(c[0] for c in p) <= 6 + 1e-4 for c in p]
    beside = [c[2] for p in tops if max(c[0] for c in p) <= 1 + 1e-4 for c in p]
    assert min(over_cap) == pytest.approx(5.5) and min(beside) == pytest.approx(5.0), (min(over_cap), min(beside))
