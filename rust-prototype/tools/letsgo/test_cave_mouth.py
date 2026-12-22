"""BUG-3d511dda: a cave mouth over the floor of an underground room is squashed into the wall row at its door (cave_mouth.py), on a made-up room: no game files."""
import hashlib
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cave_mouth as cm  # noqa: E402
import glb_merge  # noqa: E402
import wet_rules  # noqa: E402

# Diglett's Cave's entrance room: floor 6 wide (x 2..7), rows 2..6, one wall row (7) behind the way out (4, 6) = the door's cell, stand-in tile (4, 7)
ROWS = ['XXXXXXXXXX'] * 2 + ['XX......XX'] * 5 + ['XXXXXXXXXX']
FM = dict(id='room', tiles=ROWS, warps=[dict(at=[4, 6], map='out')], connections=[], map_type='MAP_TYPE_UNDERGROUND')
MAPS = {'out': dict(tilesets=[], connections=[], tiles=['.'])}
ROCK = 'cliff001_01_r010d01_grd0'
TX = -0.5


def sheets(xs, z0, z1, y0=0.4, y1=1.0):
    n = int(math.ceil((z1 - z0) / 0.25))
    step = (z1 - z0) / n
    return [((x, z0 + k * step), (x, z0 + (k + 1) * step), y0, y1) for x in xs for k in range(n)]


def make_room(tmp_path, quads, mouth=True, map_type='MAP_TYPE_UNDERGROUND'):
    out = glb_merge.Out()
    pos, idx = [], []
    for (x0, z0), (x1, z1), y0, y1 in quads:
        base = len(pos)
        for x, z, y in ((x0, z0, y0), (x1, z1, y0), (x1, z1, y1), (x0, z0, y1)):
            pos.append(((x - TX) / 0.01, y / 0.01, (z - TX) / 0.01))
        idx += [base, base + 1, base + 2, base, base + 2, base + 3]
    out.j['materials'].append(dict(name=ROCK))
    prim = dict(attributes=dict(POSITION=wet_rules._acc(out, pos, 'VEC3', 5126, 34962, True)), indices=wet_rules._acc(out, [(k,) for k in idx], 'SCALAR', 5125, 34963), material=0, mode=4)
    out.j['meshes'].append(dict(primitives=[prim]))
    out.j['nodes'] += [dict(name='root', scale=[0.01, 0.01, 0.01], translation=[TX, 0, TX], children=[1]), dict(name='mouth', mesh=0)]
    out.j['scenes'][0]['nodes'] = [0]
    path = str(tmp_path / 'room_0.glb')
    out.save(path)
    scene = dict(path='letsgo/room_0.glb', sha256=hashlib.sha256(open(path, 'rb').read()).hexdigest(), building=True, **({'mouth': True} if mouth else {}))
    entry = dict(cave=True, scenes=[scene], fit=dict(standins=[dict(kind='cave', tile=[4, 7])]))
    json.dump({'room': entry}, open(tmp_path / wet_rules.MANIFEST, 'w'))
    json.dump(dict(res=1, grid=[[0.0] * 10 for _ in range(8)]), open(tmp_path / 'room_height.json', 'w'))
    return str(tmp_path), dict(FM, map_type=map_type)


# the mouth: both legs (x 2.6..3.4 and 4.6..5.4) from the wall row (7.5) four tiles into the room; the corridor x 3.5..4.5 is open
LEGS = sheets([2.6, 2.8, 3.0, 3.2, 3.4, 4.6, 4.8, 5.0, 5.2, 5.4], 3.6, 7.5)


def zs_of(path):
    j, b = glb_merge.read(path)
    vals = glb_merge.accessor_values(j, b, 0)[0]
    return sorted({round(vals[k] * 0.01 + TX, 3) for k in range(2, len(vals), 3)}), sorted({round(vals[k] * 0.01 + TX, 3) for k in range(0, len(vals), 3)}), sorted({round(vals[k] * 0.01, 3) for k in range(1, len(vals), 3)})


def test_the_pure_squash_keeps_the_pivot_and_the_other_axes():
    assert cm.squashed((3.0, 1.0, 4.0), 2, 7.5, 0.25) == (3.0, 1.0, 6.625)
    assert cm.squashed((3.0, 1.0, 7.5), 2, 7.5, 0.25) == (3.0, 1.0, 7.5)
    assert cm.squashed((3.0, 1.0, 4.0), 0, 3.0, 0.5) == (3.0, 1.0, 4.0)


def test_the_door_side_is_where_the_room_is_and_its_far_face_the_pivot():
    assert cm.door_side(FM, (4, 7)) == (2, 7.5)
    assert cm.door_side(FM, (4, 3)) is None, 'two floor cells beside it'


def test_a_mouth_over_the_floor_is_squashed_into_the_wall_row_and_the_hash_follows(tmp_path):
    out, fm = make_room(tmp_path, LEGS)
    assert cm.apply(out, 'room', fm, log=lambda s: None, maps=MAPS) is True
    zs, xs, ys = zs_of(str(tmp_path / 'room_0.glb'))
    assert min(zs) >= 6.5 - 1e-3 and max(zs) <= 7.5 + 1e-3, 'every vertex is in the wall row'
    assert max(zs) > 7.4, 'the door face did not move'
    assert xs == [2.6, 2.8, 3.0, 3.2, 3.4, 4.6, 4.8, 5.0, 5.2, 5.4] and ys == [0.4, 1.0], 'width and height are kept'
    m = json.load(open(tmp_path / wet_rules.MANIFEST))
    assert m['room']['scenes'][0]['sha256'] == hashlib.sha256(open(tmp_path / 'room_0.glb', 'rb').read()).hexdigest()


def test_twice_is_once(tmp_path):
    out, fm = make_room(tmp_path, LEGS)
    assert cm.apply(out, 'room', fm, log=lambda s: None, maps=MAPS) is True
    once = (open(tmp_path / 'room_0.glb', 'rb').read(), open(tmp_path / wet_rules.MANIFEST, 'rb').read())
    assert cm.apply(out, 'room', fm, log=lambda s: None, maps=MAPS) is False
    assert (open(tmp_path / 'room_0.glb', 'rb').read(), open(tmp_path / wet_rules.MANIFEST, 'rb').read()) == once


def test_a_mouth_that_covers_no_floor_is_left_as_it_is(tmp_path):
    out, fm = make_room(tmp_path, sheets([2.6, 3.0, 5.0, 5.4], 6.6, 7.5))      # inside the wall row only
    before = open(tmp_path / 'room_0.glb', 'rb').read()
    assert cm.apply(out, 'room', fm, log=lambda s: None, maps=MAPS) is False
    assert open(tmp_path / 'room_0.glb', 'rb').read() == before


def test_a_map_that_is_no_underground_room_and_a_scene_that_is_no_mouth_are_left(tmp_path):
    out, fm = make_room(tmp_path, LEGS, map_type='MAP_TYPE_ROUTE')
    before = open(tmp_path / 'room_0.glb', 'rb').read()
    assert cm.apply(out, 'room', fm, log=lambda s: None, maps=MAPS) is False
    out, fm = make_room(tmp_path, LEGS, mouth=False)
    assert cm.apply(out, 'room', fm, log=lambda s: None, maps=MAPS) is False
    assert open(tmp_path / 'room_0.glb', 'rb').read() == before


def test_a_mouth_that_stands_back_in_the_cliff_is_narrowed_and_one_in_a_flat_face_is_not():
    """BUG-02976d80: at Kindle Road's way to the Ember Spa the cliff stands two rows out on one side of the door and covered half the gate."""
    flat = dict(tiles=['XXXXXXX', 'XXXXXXX', 'XXX.XXX', '.......', '.......'])
    back = dict(tiles=['XXXXXXX', 'XXXXXXX', 'XXX.XXX', '....XXX', '....XXX'])
    assert cm.recessed(flat, (3, 2)) is None
    assert cm.recessed(back, (3, 2)) == (0, 3.0, cm.MOUTH_ACROSS)
    assert cm.recessed(back, (11.5, 6)) is None, 'a way two cells wide'
