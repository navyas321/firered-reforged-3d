"""BUG-5e1a7c5e: a model's own water sheet that ends a few cells past one side of the floor is carried on there."""
import json
import struct

import sea_carried

# a made-up deck: a floor of 6 by 6 cells, the sea far to the north and west, a few cells south and east of it
CELLS = ['      '] + [' .... '] * 4 + ['      ']
SHEET = (-120.0, 14.0, -130.0, 12.0)


def glb(name, box):
    x0, x1, z0, z1 = box
    pos = [(x0, -7.0, z0), (x1, -7.0, z0), (x1, -7.0, z1), (x0, -7.0, z1)]
    uv = [(x / 8.0, z / 8.0) for x, _, z in pos]
    blob = struct.pack('<12f', *[v for p in pos for v in p]) + struct.pack('<8f', *[v for p in uv for v in p]) + struct.pack('<6I', 0, 2, 1, 0, 3, 2)
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0)], materials=[dict(name=name)],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, TEXCOORD_0=1), indices=2, material=0)])],
             bufferViews=[dict(buffer=0, byteOffset=o, byteLength=n) for o, n in ((0, 48), (48, 32), (80, 24))],
             accessors=[dict(bufferView=0, componentType=5126, count=4, type='VEC3'), dict(bufferView=1, componentType=5126, count=4, type='VEC2'),
                        dict(bufferView=2, componentType=5125, count=6, type='SCALAR')])
    return sea_carried.write(j, blob)


def corners(data):
    j, blob = sea_carried.read(data)
    return [(j['materials'][m]['name'], t) for m, t in sea_carried.triangles(j, blob)]


def covers(tris, x, z):
    for _, t in tris:
        (ax, az), (bx, bz), (cx, cz) = [(v['POSITION'][0], v['POSITION'][2]) for v in t]
        s = [(bx - ax) * (z - az) - (bz - az) * (x - ax), (cx - bx) * (z - bz) - (cz - bz) * (x - bx), (ax - cx) * (z - cz) - (az - cz) * (x - cx)]
        if all(v >= -1e-3 for v in s) or all(v <= 1e-3 for v in s):
            return True
    return False


def test_the_short_sides_of_a_water_sheet_reach_as_far_as_the_camera_sees():
    zone = dict(kind='room', cells=CELLS)
    tris = corners(sea_carried.add(glb('sea_com', SHEET), zone))
    far = sea_carried.FAR
    for x, z in ((2, 5 + far - 1), (5 + far - 1, 2), (5 + far - 1, 5 + far - 1), (-60, 5 + far - 1)):
        assert covers(tris, x, z), (x, z)
    for name, t in tris:
        assert name == 'sea_com'
        (ax, az), (bx, bz), (cx, cz) = [(v['POSITION'][0], v['POSITION'][2]) for v in t]
        assert (bx - ax) * (cz - az) - (bz - az) * (cx - ax) < 0, 'every triangle still faces up'
        for v in t:      # the picture runs on at its own scale
            assert abs(v['TEXCOORD_0'][0] - v['POSITION'][0] / 8) < 1e-3 and abs(v['TEXCOORD_0'][1] - v['POSITION'][2] / 8) < 1e-3
            assert abs(v['POSITION'][1] + 7) < 1e-4
    assert min(v['POSITION'][2] for _, t in tris for v in t) == -130.0      # the long sides stay


def test_a_pond_and_a_floor_of_its_own_keep_their_models():
    zone = dict(kind='room', cells=CELLS)
    for data in (glb('sea_com', (-3.0, 9.0, -3.0, 9.0)), glb('floor01', SHEET)):
        assert sea_carried.add(data, zone) == data
    assert sea_carried.add(glb('sea_com', SHEET), dict(kind='route', cells=CELLS)) == glb('sea_com', SHEET)      # the game carries an open sea itself
