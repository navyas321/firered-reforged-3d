"""MR-8's tool (import_diff.py) on made-up import folders: a Pokemon, a person, an object and scenery, with one
material changed in the person the way 0.7.4 changed RED's eye (BL-3116). Run: python -m pytest tools/letsgo/test_import_diff.py"""
import json
import os
import struct
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_diff as d  # noqa: E402


def make_glb(path, alpha='OPAQUE', wrap=10497, picture=b'\x89PNGfake', double=False):
    """A tiny glb: one material reading one picture through one sampler."""
    binb = picture + b'\0' * ((4 - len(picture) % 4) % 4)
    g = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binb))],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(picture))],
             images=[dict(bufferView=0, mimeType='image/png')], samplers=[dict(wrapS=wrap, wrapT=10497)],
             textures=[dict(source=0, sampler=0)],
             materials=[dict(name='eye', alphaMode=alpha, doubleSided=double, pbrMetallicRoughness=dict(baseColorTexture=dict(index=0)))])
    if alpha == 'MASK':
        g['materials'][0]['alphaCutoff'] = 0.5
    js = json.dumps(g).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    out = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(binb))
    out += struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(binb), 0x004E4942) + binb
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, 'wb').write(out)


def make_install(root, red_alpha='OPAQUE', red_wrap=10497, extra=False):
    m = os.path.join(root, 'models')
    os.makedirs(m, exist_ok=True)
    json.dump([dict(key='red', letsgo_pack='tr0022_00_red'), dict(key='pikachu', dex=25),
               dict(key='ball', letsgo_pack='ob0001_00')], open(os.path.join(m, 'slice-models.json'), 'w'))
    make_glb(os.path.join(m, 'red', 'red.glb'), red_alpha, red_wrap, double=red_alpha == 'MASK')
    make_glb(os.path.join(m, 'pikachu', 'pikachu.glb'))
    make_glb(os.path.join(m, 'ball', 'ball.glb'))
    os.makedirs(os.path.join(root, 'letsgo'), exist_ok=True)
    open(os.path.join(root, 'letsgo', 'scenery.json'), 'w').write('{}')
    if extra:
        make_glb(os.path.join(m, 'gastly', 'gastly.glb'))


def test_the_same_import_is_no_change():
    with tempfile.TemporaryDirectory() as t:
        make_install(os.path.join(t, 'a'))
        make_install(os.path.join(t, 'b'))
        report, outside = d.compare(os.path.join(t, 'a'), os.path.join(t, 'b'))
        assert outside == []
        assert len(report['person']['same']) == 1 and len(report['pokemon']['same']) == 1 and len(report['object']['same']) == 1
        assert report['scenery']['same'] == ['letsgo/scenery.json']
        assert d.main([os.path.join(t, 'a'), os.path.join(t, 'b')]) == 0


def test_reds_eye_change_is_named_and_fails_outside_allow():
    with tempfile.TemporaryDirectory() as t:
        make_install(os.path.join(t, 'old'))
        make_install(os.path.join(t, 'new'), red_alpha='MASK', red_wrap=33648)
        report, outside = d.compare(os.path.join(t, 'old'), os.path.join(t, 'new'))
        assert outside == ['models/red/red.glb']
        lines = report['person']['differ']['models/red/red.glb']
        assert any('alpha OPAQUE -> MASK' in x and 'double False -> True' in x and "'wrapS': 10497" in x and "'wrapS': 33648" in x
                   for x in lines), lines
        assert d.main([os.path.join(t, 'old'), os.path.join(t, 'new')]) == 1
        # Allowed by name or by kind: no failure.
        assert d.main([os.path.join(t, 'old'), os.path.join(t, 'new'), '--allow', 'red']) == 0
        assert d.main([os.path.join(t, 'old'), os.path.join(t, 'new'), '--allow', 'person']) == 0
        assert d.main([os.path.join(t, 'old'), os.path.join(t, 'new'), '--allow', 'pokemon']) == 1


def test_a_model_on_one_side_only_counts_and_the_models_folder_works_too():
    with tempfile.TemporaryDirectory() as t:
        make_install(os.path.join(t, 'old'))
        make_install(os.path.join(t, 'new'), extra=True)
        report, outside = d.compare(os.path.join(t, 'old', 'models'), os.path.join(t, 'new', 'models'))
        assert outside == ['gastly/gastly.glb'] and report['other']['only_new'] == ['gastly/gastly.glb']
        assert d.main([os.path.join(t, 'old', 'models'), os.path.join(t, 'new', 'models'), '--allow', 'gastly']) == 0


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
    print('ok')
