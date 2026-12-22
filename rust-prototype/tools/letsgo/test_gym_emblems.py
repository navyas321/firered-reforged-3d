"""BUG-6804e1f8: each gym's crest carries that gym's own badge, as FireRed draws it, not a plain plaque."""
import json
import struct

import import_letsgo_rooms as rooms

GYMS = ['PewterCity_Gym', 'CeruleanCity_Gym', 'VermilionCity_Gym', 'CeladonCity_Gym', 'FuchsiaCity_Gym', 'SaffronCity_Gym', 'CinnabarIsland_Gym', 'ViridianCity_Gym']


def made(tmp_path, badge):
    path = str(tmp_path / f'{badge}.glb')
    rooms.MAKERS['crest'](path, 1.0, 0.0, colour=(0.5, 0.5, 0.5), badge=badge)
    with open(path, 'rb') as f:
        data = f.read()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    return j, {m['name']: tuple(m['pbrMetallicRoughness']['baseColorFactor']) for m in j['materials']}


def test_each_of_the_eight_gyms_has_an_emblem_of_its_own(tmp_path):
    seen = set()
    for gym in GYMS:
        j, tones = made(tmp_path, gym)
        emblem = {n: t for n, t in tones.items() if n.startswith('emblem')}
        assert emblem and 'ring' in tones and 'face' in tones, (gym, list(tones))
        seen.add(json.dumps([sorted(emblem.values()), [a['count'] for a in j['accessors']], [a.get('min') for a in j['accessors']]]))
    assert len(seen) == 8, 'two gyms wear the same badge'


def test_an_emblem_keeps_its_own_colour_under_the_tiles_tone_and_stays_on_the_disc(tmp_path):
    j, tones = made(tmp_path, 'VermilionCity_Gym')
    r, g, b, _ = tones['emblem0']
    assert r > 0.8 and g > 0.6 and b < 0.4, tones
    for a in j['accessors']:
        if a['type'] == 'VEC3' and 'min' in a:
            assert -0.37 <= a['min'][0] and a['max'][0] <= 0.37 and 1.08 <= a['min'][1] and a['max'][1] <= 1.82, a
