"""ROOMS-WHOLE rule 1: a made piece wears the room's own Let's Go materials and bevelled edges, never flat coloured boxes. Made-up model and pictures."""
import json
import struct

from PIL import Image

import import_letsgo_rooms as rooms


class Model:
    """Two materials, the counter's with the larger surface of the two that name a counter."""
    def __init__(self, names, sizes):
        self.m = dict(materials=[dict(name=n, shader='', maps=[('Texture01', i)], values={}) for i, n in enumerate(names)],
                      textures=[n + '_col' for n in names], bones=[dict(name='b')])
        self.sizes = sizes

    def triangles(self, bones, drop=()):
        return [(mi, (0, 1, 2), [[(0, 0, 0), (s, 0, 0), (0, s, 0)]], None) for mi, s in enumerate(self.sizes)]


def room(tmp_path, names=('counter01_x', 'glass01_x', 'counter02_small'), sizes=(10, 4, 2)):
    for i, n in enumerate(names):
        Image.new('RGBA', (8, 8), (40 * i, 100, 150, 255)).save(str(tmp_path / (n + '_col.png')))
    return Model(names, sizes), str(tmp_path)


def glb(path):
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    return json.loads(b[20:20 + n])


def test_the_skin_of_a_role_is_the_picture_of_the_rooms_largest_material_of_it(tmp_path):
    mdl, tex = room(tmp_path)
    assert rooms.skin_for(mdl, tex, 'body').endswith('counter01_x_col.png')
    assert rooms.skin_for(mdl, tex, 'glass').endswith('glass01_x_col.png')
    assert rooms.skin_for(mdl, tex, 'cloth') is None      # the room has no seat: today's colour


def test_a_made_counter_wears_the_rooms_picture_and_has_bevelled_edges(tmp_path):
    mdl, tex = room(tmp_path)
    out = str(tmp_path / 'counter.glb')
    rooms.counter_piece(out, 1.0, 1.0, skin=rooms.room_skins(mdl, tex))
    j = glb(out)
    assert [i['name'] for i in j['images']] == ['counter01_x_col']
    assert all('baseColorTexture' in m['pbrMetallicRoughness'] for m in j['materials'])
    body = next(mesh for mesh in j['meshes'] if mesh['name'].endswith('_body'))
    assert j['accessors'][body['primitives'][0]['indices']]['count'] / 3 > 12


def test_a_made_piece_in_a_room_with_no_such_material_keeps_its_colour(tmp_path):
    mdl, tex = room(tmp_path, names=('wall01',), sizes=(3,))
    out = str(tmp_path / 'counter.glb')
    rooms.counter_piece(out, 1.0, 1.0, skin=rooms.room_skins(mdl, tex))
    assert 'images' not in glb(out)


def test_an_escalator_is_glass_sides_treads_and_a_dark_handrail(tmp_path):
    mdl, tex = room(tmp_path, names=('glass01_x', 'stairs01', 'display01'), sizes=(5, 5, 5))
    for down, piece in ((False, rooms.escalator_up_piece), (True, rooms.escalator_down_piece)):
        out = str(tmp_path / f'esc{int(down)}.glb')
        rooms.SKIN[0] = rooms.room_skins(mdl, tex)
        try:
            piece(out, 1.0, 3.0)
        finally:
            rooms.SKIN[0] = None
        j = glb(out)
        assert sorted(m['name'] for m in j['materials']) == ['glass', 'handrail', 'treads']
        assert sorted(i['name'] for i in j['images']) == ['display01_col', 'glass01_x_col', 'stairs01_col']
