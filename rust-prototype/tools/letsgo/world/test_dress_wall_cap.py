import json
import os

from PIL import Image

import made_gates
import made_tiled
import make_zone


def test_a_wall_block_s_top_wears_the_dress_s_cap_material():
    """The Tanoby chambers' wall tops wore their faces' picture: top and face of one teal (BUG-5e1a7bb9)."""
    blocks = [(0, b, (0.0, 0.0, 1.0, 1.0)) for _, b in made_gates.parts('dress_wall', 1)]
    plain = made_gates.built('dress_wall', blocks, [], [{}, {}])
    assert [p['material'] for p in plain['meshes'][0]['polys']] == [0]
    capped = made_gates.built('dress_wall', blocks, [], [{}, {}], top=(1, (0.0, 0.0, 1.0, 1.0)))
    faces = {p['material']: len(p['faces']) // 6 for p in capped['meshes'][0]['polys']}
    assert faces == {0: 4, 1: 1}, 'four faces wear the wall, the top the cap'


def test_the_tower_s_stand_is_one_counter_on_every_floor():
    """FireRed draws one stand on 1F to 8F, its lamps counting the floor: every variant of its cells is counter (BUG-5e1a7b85)."""
    floors = [((0x2EB, 0x390, 0x2ED), (0x2F3, 0x398, 0x2F5)), ((0x2EB, 0x390, 0x2ED), (0x2F3, 0x399, 0x2F5)),
              ((0x2EB, 0x392, 0x2ED), (0x2F3, 0x399, 0x2F5)), ((0x2EB, 0x393, 0x2ED), (0x2F3, 0x399, 0x2F5)),
              ((0x394, 0x395, 0x396), (0x2F3, 0x399, 0x2F5)), ((0x394, 0x395, 0x396), (0x39C, 0x39D, 0x39E)),
              ((0x397, 0x393, 0x39F), (0x39C, 0x39D, 0x39E)), ((0x397, 0x393, 0x39F), (0x39A, 0x399, 0x39B))]
    for seventh, eighth in floors:
        found = made_tiled.of_tiles([seventh, eighth, (0x2FB, 0x382, 0x2FD)], 'trainer_tower')['counters']
        assert found == {(x, z) for x in range(3) for z in range(3)}, [hex(t) for t in seventh + eighth]


def donor(folder, pictures):
    """A donor of our own shapes: one material and one flat picture a name of `pictures` {name: grey}."""
    names = list(pictures)
    for name, grey in pictures.items():
        Image.new('RGBA', (4, 4), (grey, grey, grey, 255)).save(folder / (name + '.png'))
    materials = [dict(name=n, shader='FieldObjectShader', maps=[('Texture01', i)], switches={}, values={}, colors={}) for i, n in enumerate(names)]
    settings = [dict(name=n, shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture=n, sampler={})]) for n in names]
    blocks = [(i, b, (0.0, 0.0, 1.0, 1.0)) for i in range(len(names)) for _, b in made_gates.parts('dress_floor', 1)]
    return made_gates.built('dress_floor', blocks, names, materials), settings


def test_a_material_again_differs_in_its_name_and_first_picture_alone():
    materials = [dict(name='wall', shader='s', maps=[('Texture01', 0), ('Other', 0)], values={})]
    settings = [dict(name='wall', maps=[dict(slot='Texture01', picture='a', sampler={}), dict(slot='Other', picture='a', sampler={})])]
    textures, again, said, number = made_gates.repictured(['a'], materials, settings, 0, 'pale')
    assert (textures, number, len(materials), len(settings)) == (['a', 'pale'], 1, 1, 1)
    assert again[1] == dict(materials[0], name='wall_top', maps=[('Texture01', 1), ('Other', 0)])
    assert said[1]['name'] == 'wall_top' and [m['picture'] for m in said[1]['maps']] == ['pale', 'a']


def test_a_skin_s_row_can_write_a_picture_of_its_own(tmp_path, monkeypatch):
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'theirs').mkdir()
    (tmp_path / 'zones' / 'z.json').write_text(json.dumps(dict(source=dict(pack='z'))))
    Image.new('RGBA', (2, 2), (100, 100, 100, 255)).save(tmp_path / 'theirs' / 'p.png')
    table = tmp_path / 'dress.json'
    table.write_text(json.dumps(dict(skins=dict(s=[dict({'from': 'z'}, picture='p', gain=1.2, new='pale')]))))
    monkeypatch.setattr(make_zone, 'DRESS', str(table))
    monkeypatch.setattr(make_zone, 'read_source', lambda *a: (None, None, str(tmp_path / 'theirs')))
    make_zone.skinned('r', str(tmp_path), str(tmp_path), str(tmp_path), 's')
    assert Image.open(tmp_path / 'pale.png').getpixel((0, 0)) == (120, 120, 120, 255)


def made_wall(tmp_path, monkeypatch, row):
    """(what kind_dress() built as the wall's block: [(its material's picture's grey, faces)], the sill's picture or None)."""
    for name in ('world/zones', 'theirs', 'donor'):
        (tmp_path / name).mkdir(parents=True, exist_ok=True)
    (tmp_path / 'world' / 'zones' / 'z.json').write_text(json.dumps(dict(source=dict(pack='z'))))
    model, settings = donor(tmp_path / 'donor', dict(floor=50, wall=100))
    Image.new('RGBA', (4, 4), (100, 100, 100, 255)).save(tmp_path / 'theirs' / 'p.png')
    skin = [dict({'from': 'z'}, picture='p', gain=0.6, over=['wall']), dict({'from': 'z'}, picture='p', gain=1.2, new='pale'),
            dict({'from': 'z'}, picture='p', gain=1.4, new='sill')]
    entry = dict({'from': 'z'}, skin='s', floor='floor', wall='wall', **row)
    table = tmp_path / 'dress.json'
    table.write_text(json.dumps(dict(made=['room_k'], kinds=dict(room_k=entry), skins=dict(s=skin), edges={})))
    monkeypatch.setattr(make_zone, 'DRESS', str(table))
    reads = {'theirs': str(tmp_path / 'theirs')}
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, str(tmp_path / 'donor')) if not reads.pop('donor_next', None) else None)
    seen = []

    def glb(shaped, wears, pictures, *a, **k):
        seen.append((shaped, wears, pictures.texdir))
        return b'glb%d' % len(seen), []
    monkeypatch.setattr(make_zone, 'zone_glb', glb)
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    real = make_zone.skinned

    def skinned(romfs, world, work, texdir, name):
        with monkeypatch.context() as m:
            m.setattr(make_zone, 'read_source', lambda *a: (None, None, str(tmp_path / 'theirs')))
            real(romfs, world, work, texdir, name)
    monkeypatch.setattr(make_zone, 'skinned', skinned)
    dress, _ = make_zone.kind_dress('r', str(tmp_path / 'world'), str(tmp_path), 'room_k')

    def grey(wears, i, folder):
        return Image.open(os.path.join(folder, wears[i]['maps'][0]['picture'] + '.png')).getpixel((0, 0))[0]
    shaped, wears, folder = seen[1]      # the floor is built first, then the wall
    block = sorted((grey(wears, p['material'], folder), len(p['faces']) // 6) for p in shaped['meshes'][0]['polys'])
    cap = dress.get('room_cap')
    return block, cap and grey(cap[0][1], cap[1], cap[0][2].texdir)


def test_a_wall_block_s_top_is_paler_than_its_face_by_the_dress_s_ratio(tmp_path, monkeypatch):
    """BUG-5e1a7bb9: face 0.6 of the picture, top 1.2: a top twice its face, in the wall's own material."""
    block, sill = made_wall(tmp_path, monkeypatch, dict(top='pale', sill='sill'))
    assert block == [(60, 4), (120, 1)] and sill == 140


def test_a_row_with_a_cap_and_no_top_gives_a_block_of_one_material(tmp_path, monkeypatch):
    block, sill = made_wall(tmp_path, monkeypatch, dict(cap='floor'))
    assert block == [(60, 5)], 'the twelve kinds with a `cap` keep their blocks'
