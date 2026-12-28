"""The maker's steps with Pieces' own readers, not stand-ins: a piece cut from a made-up room model, written as a .glb and read back
(BUG-893e1a13: a stand-in handed a flat list where the reader hands (n, 3, 3) arrays, and the run stopped)."""
import json
import struct

import numpy as np
import pytest

import make_zone
from test_make_zone import folder, part

SETTINGS = [dict(name='r', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='leaf', sampler={})])]


def solid(*boxes):
    """A mesh of gfbmdl.load's form holding the given boxes (x0, y0, z0, x1, y1, z1), each with its sides and top."""
    data, faces = b'', []
    for x0, y0, z0, x1, y1, z1 in boxes:
        c = lambda i, j, k: ((x0, x1)[i], (y0, y1)[j], (z0, z1)[k])
        for a, b, d, e in (((0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)), ((0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)), ((0, 0, 0), (0, 0, 1), (0, 1, 1), (0, 1, 0)),
                           ((1, 0, 0), (1, 0, 1), (1, 1, 1), (1, 1, 0)), ((0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1))):
            for one in (a, b, d, a, d, e):
                faces.append(len(faces))
                data += struct.pack('<3f2f', *c(*one), 0.25, 0.75)
    return dict(polys=[dict(material=0, faces=faces)], attrs=[dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)], data=data)


@pytest.fixture
def pieces(tmp_path, monkeypatch):
    """Real Pieces over a room model of three parts: a desk (the computer's words), a counter and a rock, each its own bone."""
    names = ['pc01_1', 'counter02_com', 'iwa_rock']
    meshes = [solid((0, 0, 0, 150, 75, 70)), solid((0, 0, 0, 100, 70, 100)), solid((0, 0, 0, 100, 60, 100))]
    model = dict(textures=['leaf'], materials=[dict(name='r', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 bones=[dict(part(), name=n) for n in names], meshes=meshes, groups=[dict(bone=i, mesh=i) for i in range(3)])
    texdir = folder(tmp_path / 'tex', leaf=(90, 90, 90, 255))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, SETTINGS, texdir))
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)
    for zone in (make_zone.COMPUTER_ROOM, make_zone.LAND_BOULDER, 'z'):
        (world / 'zones' / (zone + '.json')).write_text(json.dumps(dict(zone=zone, source=dict(pack='made/up'))))
    return make_zone.Pieces('no romfs', str(world), str(tmp_path))


def check(made, pieces):
    """What every caller takes from a piece: (its file, its pictures, its width, whether it hangs), and its triangles part by part."""
    uri, used, wide, hangs = made
    assert isinstance(uri, str) and all(isinstance(u, str) for u in used) and isinstance(hangs, bool) and float(wide) >= 0
    triangles = pieces.triangles(uri)
    assert triangles and all(np.asarray(t).shape[1:] == (3, 3) for t in triangles)
    make_zone.on_wall(triangles, [0.0, 2.0, 0.5, 1.5, 3.0])


def test_a_part_and_a_counter_of_a_room_are_cut_written_and_read_back(pieces):
    check(pieces.part('z', 'counter02', run=True), pieces)
    check(pieces.part('z', 'pc01_1'), pieces)
    assert all(float(v) > 0 for v in pieces.size[pieces.part('z', 'pc01_1')[0]])


def test_a_computer_turned_along_the_wall_is_stood_from_its_own_file(pieces):
    rows, files = make_zone.computer(pieces, 3, 4, 0.0, 90, rows=['#########'] * 4 + ['.........'] + ['#########'])
    assert rows[0]['turn'] == 90 and files
    json.dumps(rows)


def test_a_boulder_of_a_model_is_cut_written_and_read_back(pieces):
    check(pieces.boulder(make_zone.LAND_BOULDER, 0, small=True), pieces)


def test_the_way_in_s_shade_is_made_by_rule_and_stood(tmp_path):
    walls = ['tttttt', 'tt??tt', 'ttbbtt', 'tt  tt', 't    t']
    zone = dict(zone='z', kind='route', walls=walls, heights=[[100] * 6] * 5,
                doors=[dict(cells=[[2, 3], [3, 3]], dir='north', to='w'), dict(cells=[[1, 4]], dir='south', to='v')])
    pieces = make_zone.Pieces('no romfs', str(tmp_path), str(tmp_path))
    rows, files = make_zone.way_shades(zone, pieces)
    assert rows and all((tmp_path / r['model']).is_file() for r in rows)
    json.dumps(rows)
