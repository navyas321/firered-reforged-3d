"""A written .glb holds only the textures its materials sample, each picture+sampler once (12-08: the models' repeat twins
were decoded by the game for nothing)."""
import json
import os
import struct
import sys
import tempfile

import pytest
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402

REPEAT, CLAMP, MIRROR = 10497, 33071, 33648


def read_json(path):
    with open(path, 'rb') as f:
        f.seek(12)
        n, _ = struct.unpack('<II', f.read(8))
        return json.loads(f.read(n))


def pictures(work, names):
    paths = []
    for i, name in enumerate(names):
        p = os.path.join(work, name + '.png')
        Image.new('RGBA', (8, 8), (40 * i, 90, 200 - 40 * i, 255)).save(p)
        paths.append(p)
    return paths


def test_a_written_glb_has_no_texture_that_no_material_samples():
    work = tempfile.mkdtemp()
    col, sdw, cloud, fire = pictures(work, ['col', 'sdw', 'cloud', 'fire'])
    g = gf2glb.GLB()
    # A body as char2glb makes it (char_extras, char2glb.py:53-75 and :1124-1132): its colour picture mirrored on u, its shade
    # clamped, a light picture as the cloud; each wrapped() leaves the repeat texture image() made behind.
    base = g.wrapped(g.image(col), (2, 0))
    shade = g.wrapped(g.image(sdw), (1, 1))
    lg = dict(kind=8, tex=[base, shade, -1, -1, -1, -1], cloud=g.image(cloud))
    body = g.material('Body', col, False, False, extras=lg)
    pbr = g.j['materials'][body]['pbrMetallicRoughness']
    pbr['baseColorTexture']['index'] = g.wrapped(pbr['baseColorTexture']['index'], (2, 0))
    # The same material asked for again (another mesh of it, char2glb.py:1124-1132): its already wrapped colour is wrapped
    # again, a second texture of the same picture and sampler.
    assert g.material('Body', col, False, False, extras=lg) == body
    pbr['baseColorTexture']['index'] = g.wrapped(pbr['baseColorTexture']['index'], (2, 0))
    # A flame (char2glb.py:1116-1120): its emissiveTexture is the very dict of its baseColorTexture.
    flame = g.j['materials'][g.material('Flame', fire, False, True, None, dict(kind=5, tex=[-1] * 6, cloud=-1))]
    flame['emissiveTexture'] = flame['pbrMetallicRoughness']['baseColorTexture']
    made = len(g.j['textures'])
    assert made == 7, g.j["textures"]
    out = os.path.join(work, 'm.glb')
    g.save(out)

    j = read_json(out)
    textures, samplers, images = j['textures'], j['samplers'], j['images']

    def drawn(t):
        s = samplers[textures[t]['sampler']]
        return images[textures[t]['source']]['name'], s['wrapS'], s['wrapT']

    b, f = j['materials']
    named = {b['pbrMetallicRoughness']['baseColorTexture']['index'], f['pbrMetallicRoughness']['baseColorTexture']['index'],
             f['emissiveTexture']['index'], b['extras']['lg']['cloud']} | {t for t in b['extras']['lg']['tex'] if t >= 0}
    # Kept: the mirrored colour (once), the clamped shade, the cloud and the fire, nothing else.
    assert sorted(named) == list(range(len(textures))) == [0, 1, 2, 3], (named, textures)
    assert drawn(b['pbrMetallicRoughness']['baseColorTexture']['index']) == ('col', MIRROR, REPEAT)
    assert b['extras']['lg']['tex'] == [b['pbrMetallicRoughness']['baseColorTexture']['index'], b['extras']['lg']['tex'][1], -1, -1, -1, -1]
    assert drawn(b['extras']['lg']['tex'][0]) == ('col', MIRROR, REPEAT)
    assert drawn(b['extras']['lg']['tex'][1]) == ('sdw', CLAMP, CLAMP)
    assert drawn(b['extras']['lg']['cloud']) == ('cloud', REPEAT, REPEAT)
    assert drawn(f['pbrMetallicRoughness']['baseColorTexture']['index']) == ('fire', REPEAT, REPEAT)
    assert f['emissiveTexture']['index'] == f['pbrMetallicRoughness']['baseColorTexture']['index']
    assert f['extras']['lg']['cloud'] == -1 and f['extras']['lg']['tex'] == [-1] * 6


def test_a_material_naming_a_texture_the_file_lacks_stops_the_save():
    work = tempfile.mkdtemp()
    g = gf2glb.GLB()
    g.material('Body', None, False, False, extras=dict(kind=8, tex=[3, -1, -1, -1, -1, -1], cloud=-1))
    with pytest.raises(ValueError, match='names texture 3 of 0'):
        g.save(os.path.join(work, 'none.glb'))
    g.image(pictures(work, ['col'])[0])
    with pytest.raises(ValueError, match='names texture 3 of 1'):
        g.save(os.path.join(work, 'one.glb'))
