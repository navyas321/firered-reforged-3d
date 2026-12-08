"""A written .glb holds only the textures its materials sample (12-08: the models' repeat twins were decoded by the game for nothing)."""
import json
import os
import struct
import sys
import tempfile

from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402


def read_json(path):
    with open(path, 'rb') as f:
        f.seek(12)
        n, _ = struct.unpack('<II', f.read(8))
        return json.loads(f.read(n))


def test_a_written_glb_has_no_texture_that_no_material_samples():
    work = tempfile.mkdtemp()
    pics = []
    for name, colour in (('col', (200, 40, 40, 255)), ('sdw', (40, 40, 200, 255)), ('cloud', (90, 90, 90, 255))):
        p = os.path.join(work, name + '.png')
        Image.new('RGBA', (8, 8), colour).save(p)
        pics.append(p)
    g = gf2glb.GLB()
    col, sdw, cloud = (g.image(p) for p in pics)
    # As char2glb's char_extras does: the colour picture clamped, the shade mirrored on u; both leave a repeat twin behind.
    col_c = g.wrapped(col, (1, 1))
    sdw_m = g.wrapped(sdw, (2, 0))
    assert len(g.j['textures']) == 5
    g.material('Body', None, False, False, extras=dict(kind=8, tex=[col_c, sdw_m, -1, -1, -1, -1], cloud=cloud))
    g.j['materials'][0]['pbrMetallicRoughness']['baseColorTexture'] = dict(index=col_c)
    # A second material given the same extras dict (one holder, two materials): renumbered once.
    g.material('Body2', None, False, False, extras=g.j['materials'][0]['extras']['lg'])
    out = os.path.join(work, 'm.glb')
    g.save(out)

    j = read_json(out)
    textures, samplers, images = j['textures'], j['samplers'], j['images']
    named = set()
    for m in j['materials']:
        lg = m['extras']['lg']
        named.update(t for t in lg['tex'] if t >= 0)
        named.add(lg['cloud'])
    named.add(j['materials'][0]['pbrMetallicRoughness']['baseColorTexture']['index'])
    assert sorted(named) == list(range(len(textures))), (named, textures)
    assert len(textures) == 3

    def picture(t):
        return images[textures[t]['source']]['name']

    def wrap(t):
        s = samplers[textures[t]['sampler']]
        return s['wrapS'], s['wrapT']

    for m in j['materials']:
        lg = m['extras']['lg']
        assert (picture(lg['tex'][0]), wrap(lg['tex'][0])) == ('col', (33071, 33071))
        assert (picture(lg['tex'][1]), wrap(lg['tex'][1])) == ('sdw', (33648, 10497))
        assert lg['tex'][2:] == [-1, -1, -1, -1]
        assert (picture(lg['cloud']), wrap(lg['cloud'])) == ('cloud', (10497, 10497))
    base = j['materials'][0]['pbrMetallicRoughness']['baseColorTexture']['index']
    assert base == j['materials'][0]['extras']['lg']['tex'][0]
