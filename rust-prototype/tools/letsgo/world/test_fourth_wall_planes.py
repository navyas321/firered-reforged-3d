"""BUG-5e1a7c5d, 12-31 13:08: hatched stripes on the top of the fourth wall in RED's home, two faces in one plane. No face of a fourth
wall shares a plane with another that looks the same way; with FIRERED_MADE_WORLD named, over every made room."""
import glob
import json
import os

import pytest

import fourth_wall
from test_fourth_wall import _faces, _model, _quad, _zone


def _fights(data):
    """[(name, name, area)] of a fourth wall's faces that share a plane and a way with another face."""
    planes, out = {}, []
    for name, at, normal in _faces(data):
        found = fourth_wall._plane_of([dict(POSITION=p, NORMAL=normal) for p in at])
        if found:
            planes.setdefault(found[:2], []).append((found[2], found[3], name))
    for faces in planes.values():
        faces.sort(key=lambda f: f[0])
        for i, (at, flat, name) in enumerate(faces):
            for other, there, second in faces[i + 1:]:
                if other - at >= fourth_wall.NEAR:
                    break
                if (name.endswith('_fourthwall') or second.endswith('_fourthwall')) and fourth_wall._over(flat, there) > 1e-3:
                    out.append((name, second, round(at, 3)))
    return out


def test_the_fourth_wall_s_top_and_the_room_s_own_do_not_share_a_plane():
    # a post of the room's own, its top at the height of the black on the fourth wall
    post = [('wood02', _quad([(2.0, 2.0, 7), (3.0, 2.0, 7), (3.0, 2.0, 6), (2.0, 2.0, 6)], (0, 1, 0)))]
    assert _fights(fourth_wall.add(_model(post), _zone())) == []


def _bare(data):
    j, binary = fourth_wall.read(data)
    names = [m.get('name', '') for m in j.get('materials', [])]
    for mesh in j['meshes']:
        mesh['primitives'] = [p for p in mesh['primitives'] if not names[p.get('material', 0)].endswith('_fourthwall')]
    for node in j.get('nodes', []):
        if 'mesh' in node and not j['meshes'][node['mesh']]['primitives']:
            del node['mesh']
    return fourth_wall.write(j, binary)


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='no made world named')
def test_in_every_made_room_no_fourth_wall_face_shares_a_plane():
    world = os.environ['FIRERED_MADE_WORLD']
    rooms, wrong = 0, []
    for path in sorted(glob.glob(os.path.join(world, 'zones', '*.json'))):
        with open(path, encoding='utf-8') as f:
            zone = json.load(f)
        model = os.path.join(world, 'models', zone.get('zone', '') + '.glb')
        if zone.get('kind') not in ('room', 'gate') or zone.get('sky') or not os.path.exists(model):
            continue
        with open(model, 'rb') as f:
            data = fourth_wall.add(_bare(f.read()), zone)
        rooms += 1
        found = _fights(data)
        if found:
            wrong.append((zone['zone'], len(found), found[:3]))
    assert rooms > 100
    assert not wrong, '%d of %d rooms: %s' % (len(wrong), rooms, wrong[:8])
