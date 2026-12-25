"""EY-10 (D-306, MF-14): a left and right eye pair shows one frame, mirrored. Pairs are told from the pack itself (names
of one eye's left and right, one shared picture with a mirror wrap, raw ranges side by side); mirror-equal pairs and
pictures of one frame are never touched; a pair reading different frames moves by the one smallest step that puts its
centre on a mirror edge; a tie is the fine-tune table's (eye_pair_step). The real GASTLY check needs your own Let's Go
files (FIRERED_LETSGO_ROMFS) and is skipped without them.
Run: python -m pytest tools/letsgo/test_eye_pairs.py (or run the file)."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from PIL import Image
import char2glb
import mips

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


def made_up(names=('EyeL', 'EyeR'), right=(0.016, 0.244), left=(0.256, 0.484), scale=2.0, translate=1.75, wrap=(2, 0),
            pictures=('eye', 'eye'), shader='PokeDefaultShader'):
    """A model with two eye materials, each one quad of the given raw U range (V 0.77..0.96), and the picture folder."""
    d = tempfile.mkdtemp()
    for p in set(pictures):
        Image.fromarray(np.full((64, 256, 4), 220, np.uint8), 'RGBA').save(os.path.join(d, p + '.png'))
    mats, uvs, polys = [], [], []
    for k, (name, (lo, hi), pic) in enumerate(zip(names, (left, right), pictures)):
        mats.append(dict(name=name, shader=shader, maps=[('Col0Tex', list(pictures).index(pic))], wraps={'Col0Tex': wrap},
                         switches={}, values={'ColorUVScaleU': scale, 'ColorUVScaleV': 1.0, 'ColorUVTranslateU': translate}, colors={}))
        b = len(uvs)
        uvs += [(lo, 0.77), (hi, 0.77), (hi, 0.96), (lo, 0.96)]
        polys.append(dict(material=k, faces=[b, b + 1, b + 2, b, b + 2, b + 3]))
    m = dict(materials=mats, textures=list(dict.fromkeys(pictures)), groups=[dict(mesh=0, bone=0, layer=0)], meshes=[dict(polys=polys)])
    return m, d, {0: (len(uvs), {3: uvs})}


def run(m, d, decoded, pack='made_up'):
    return char2glb.eye_pair_rests(m, d, True, decoded, pack)


def test_a_pair_is_told_from_the_pack_itself():
    m, _, dec = made_up()
    assert len(char2glb.eye_pairs(m, dec)) == 1
    m, _, dec = made_up(names=('LEye', 'REye'))
    assert len(char2glb.eye_pairs(m, dec)) == 1
    for kw in (dict(names=('EyeA', 'EyeB')), dict(names=('BodyL', 'BodyR')), dict(pictures=('eye', 'eye2')),
               dict(wrap=(0, 0)), dict(left=(0.1, 0.3))):
        m, _, dec = made_up(**kw)
        assert char2glb.eye_pairs(m, dec) == [], kw
    assert char2glb._side('EyeL') == ('L', 'eye') and char2glb._side('REye') == ('R', 'eye')
    assert char2glb._side('Eyel') is None and char2glb._side('Eye') is None


def test_the_smallest_step_puts_the_pair_on_a_mirror_edge():
    # Centre 4.25 (translate 1.875, written 3.75): the nearest mirror edge 4.0, one step of -0.25.
    m, d, dec = made_up(translate=1.875)
    out, rep = run(m, d, dec)
    assert rep[0]['state'] == 'moved' and rep[0]['step'] == -0.25, rep
    assert rep[0]['mismatch_after'] == 0.0
    assert out == {0: (3.5, 0.0), 1: (3.5, 0.0)}


def test_a_tie_waits_for_its_fine_tune_row():
    # Centre 1.5 (eyes at 1.12..1.48 and 1.52..1.88, not on the picture's half lines): edges 1.0 and 2.0 are as near.
    # Without a row nothing changes.
    m, d, dec = made_up(right=(0.06, 0.24), left=(0.26, 0.44), translate=1.0)
    out, rep = run(m, d, dec)
    assert out == {} and rep[0]['state'] == 'tie' and sorted(rep[0]['steps']) == [-0.5, 0.5], rep
    import model_tuning
    real = model_tuning.find
    try:
        model_tuning.find = lambda pack, part, fix: 0.5 if (pack, part, fix) == ('made_up', 'EyeL/EyeR', 'eye_pair_step') else None
        out, rep = run(m, d, dec)
        assert rep[0]['state'] == 'moved by row' and out == {0: (2.5, 0.0), 1: (2.5, 0.0)}, rep
        model_tuning.find = lambda pack, part, fix: 0.25 if fix == 'eye_pair_step' else None
        try:
            run(m, d, dec)
        except ValueError:
            pass
        else:
            raise AssertionError('a row that is not one of the tied steps was taken')
    finally:
        model_tuning.find = real


def test_mirror_equal_pairs_and_one_frame_pictures_are_never_touched():
    # The usual layout: the pair centred on the mirror edge 3.0 (raw 0.764..0.98 and 1.02..1.236 at translate 1.0).
    m, d, dec = made_up(right=(0.764, 0.98), left=(1.02, 1.236), translate=1.0)
    out, rep = run(m, d, dec)
    assert out == {} and rep[0]['state'] == 'equal' and rep[0]['mismatch_before'] == 0.0, rep
    # One picture, two drawn eyes (D-313), by the materials' own numbers: JIGGLYPUFF's layout at scale 1 spans
    # [1.0, 1.5], one eye in each quarter; KOFFING's at scale 2 spans [1.0, 2.0], one eye in each half.
    for kw in (dict(scale=1.0, translate=1.0),
               dict(scale=2.0, translate=1.0, right=(0.008, 0.242), left=(0.258, 0.492))):
        m, d, dec = made_up(**kw)
        out, rep = run(m, d, dec)
        assert out == {} and rep[0]['state'] == 'one picture, two drawn eyes', (kw, rep)
    # GASTLY's numbers (translate 1.75) span 1.78..2.72: not on the half lines, so not two drawn eyes.
    m, _, dec = made_up()
    assert not char2glb.two_drawn_eyes(m, char2glb.eye_pairs(m, dec)[0])


def test_a_person_never_reaches_the_rule():
    m, d, dec = made_up(shader='CharaEyeShader')
    assert not char2glb.is_pokemon_model(m)
    assert 'eye pair shows one frame, mirrored (EY-10)' in char2glb.POKEMON_ONLY_RULES


def test_gastly_shows_a_pupil_in_both_eyes():
    if not ROMFS or not os.path.isdir(ROMFS):
        try:
            import pytest
            pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        except ImportError:
            print('skipped: FIRERED_LETSGO_ROMFS is not set')
            return
    import io, json, struct, gfpak
    import import_letsgo_pokemon as ilp
    pack = os.path.join(ROMFS, 'bin', 'archive', 'pokemon', 'pm0092_00.gfpak')
    with tempfile.TemporaryDirectory() as t:
        out = os.path.join(t, 'gastly.glb')
        info = char2glb.convert(pack, out, clips=ilp.clips_for(pack), size_rule=ilp.drawn_height, texdir=os.path.join(t, 'tex'))
        pair = [r for r in info['eye_pairs'] if r['left'] == 'EyeL'][0]
        # (raw + 1.75) x 2 puts GASTLY's two eyes mirrored on the open cell: no step is needed any more.
        assert pair['state'] == 'equal' and pair['mismatch_before'] == 0.0, pair
        d = open(out, 'rb').read()
        n = struct.unpack_from('<I', d, 12)[0]
        j = json.loads(d[20:20 + n])
        b = d[28 + n:]
        def acc(i, comps):
            a = j['accessors'][i]
            v = j['bufferViews'][a['bufferView']]
            fmt = {5126: 'f', 5125: 'I'}[a['componentType']]
            return np.array(struct.unpack_from('<%d%s' % (a['count'] * comps, fmt), b, v.get('byteOffset', 0))).reshape(a['count'], comps)
        dark = {}
        for mesh in j['meshes']:
            for p in mesh['primitives']:
                mat = j['materials'][p['material']]
                if mat['name'] not in ('EyeL', 'EyeR'):
                    continue
                src = j['images'][j['textures'][mat['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]
                v = j['bufferViews'][src['bufferView']]
                img = mips.rgba(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']])[..., :3]
                uv = acc(p['attributes']['TEXCOORD_0'], 2)
                tri = uv[acc(p['indices'], 1).astype(int).ravel()].reshape(-1, 3, 2)
                g = np.linspace(0, 1, 25)
                a_, b_ = np.meshgrid(g, g)
                keep = (a_ + b_) <= 1
                w = np.stack([a_[keep], b_[keep], 1 - a_[keep] - b_[keep]], 1)
                pts = np.einsum('pk,tkd->tpd', w, tri).reshape(-1, 2)
                u = np.mod(pts[:, 0], 2.0); u = np.where(u > 1, 2 - u, u)
                vv = np.mod(pts[:, 1], 1.0)
                H, W = img.shape[:2]
                px = img[np.clip((vv * H).astype(int), 0, H - 1), np.clip((u * W).astype(int), 0, W - 1)]
                dark[mat['name']] = int((px.max(-1) < 80).sum())
        assert dark.get('EyeL', 0) > 0 and dark.get('EyeR', 0) > 0, 'no pupil shown: %s' % dark


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')
