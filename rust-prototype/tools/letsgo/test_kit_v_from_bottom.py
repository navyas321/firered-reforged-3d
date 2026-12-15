"""BUG-ba92c067: the kit's pieces read their pictures the right way up. Every model of the kit pack (field/buildmodel.gfpak: the Strength
boulder, the encounter grass, the flowers, the cut tree, the door panels, the things) counts V from the bottom of its pictures; glTF counts it
from the top. Read as it was, the boulder's coordinates (V 0.01 to 0.69) fell half on the plain top of its picture, above its carved panels, and
every boulder made from the kit (Tanoby Key's, Victory Road's) was a plain grey block. The first tests use a hand-made model; the last reads
your own Let's Go files (FIRERED_LETSGO_ROMFS) and is skipped without them.
usage: python -m pytest test_kit_v_from_bottom.py
"""
import os
import sys

import numpy as np
import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_kit as kit  # noqa: E402
import floor_check  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')

# One triangle of one material, its two sets of coordinates told apart.
MODEL = dict(textures=['rock'], bones=[dict(name='kairiki_rock')], groups=[dict(mesh=0)],
             meshes=[dict(polys=[dict(material=0, faces=[0, 1, 2])])],
             materials=[dict(name='rock', shader='FieldObjectShader', maps=[('Texture01', 0)], values={}, colors={}, switches={})])
COLS = {0: [(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (0.0, 100.0, 0.0)], 1: [(0.0, 0.0, 1.0, 1.0)] * 3,
        3: [(0.25, 0.1), (0.75, 0.1), (0.25, 0.6)], 4: [(0.5, 0.2), (0.5, 0.3), (0.5, 0.4)]}


def coordinates(path):
    """{material name: (first coordinates, second coordinates)} of the piece at `path`, a corner a row (three a triangle)."""
    j, b = floor_check.load(path)
    return {j['materials'][p['material']]['name']: (floor_check.accessor(j, b, p['attributes']['TEXCOORD_0']),
                                                     floor_check.accessor(j, b, p['attributes']['TEXCOORD_1']))
            for p in j['meshes'][0]['primitives']}


def test_a_kit_model_is_written_with_v_counted_from_the_top(monkeypatch, tmp_path):
    monkeypatch.setattr(kit.gfbmdl, 'load', lambda d: MODEL)
    monkeypatch.setattr(kit, 'decode_vertices', lambda mesh: (3, COLS))
    out = str(tmp_path / 'boulder.glb')
    kit.whole_model(b'', str(tmp_path), out)
    uv0, uv1 = coordinates(out)['rock']
    assert np.allclose(uv0, [[0.25, 0.9], [0.75, 0.9], [0.25, 0.4]], atol=1e-6), 'the fault: V was written as the kit pack counts it'
    assert np.allclose(uv1, [[0.5, 0.8], [0.5, 0.7], [0.5, 0.6]], atol=1e-6)


def test_a_door_panel_kept_on_its_origin_reads_the_same_way(monkeypatch, tmp_path):
    monkeypatch.setattr(kit.gfbmdl, 'load', lambda d: MODEL)
    monkeypatch.setattr(kit, 'decode_vertices', lambda mesh: (3, COLS))
    out = str(tmp_path / 'door.glb')
    kit.whole_model(b'', str(tmp_path), out, keep_origin=True)
    assert np.allclose(coordinates(out)['rock'][0], [[0.25, 0.9], [0.75, 0.9], [0.25, 0.4]], atol=1e-6)


def test_a_piece_cut_from_an_area_or_a_room_keeps_its_coordinates(tmp_path):
    # piece_from_tris unasked (the area cuts: signpost, fence, ladder, cave mouth, trees; the rooms' pieces) writes V as it reads it
    out = str(tmp_path / 'cut.glb')
    kit.piece_from_tris(MODEL, str(tmp_path), [(0, (0, 1, 2), COLS, [(0.0, 0.0, 1.0)] * 3)], out, (0, 0, 0))
    uv0, uv1 = coordinates(out)['rock']
    assert np.allclose(uv0, [[0.25, 0.1], [0.75, 0.1], [0.25, 0.6]], atol=1e-6)
    assert np.allclose(uv1, [[0.5, 0.2], [0.5, 0.3], [0.5, 0.4]], atol=1e-6)


def picture_of(path, texdir, material):
    """The picture (an array, rows from the top) the piece at `path` gives `material` as its base colour, read from `texdir`."""
    from PIL import Image
    j, _ = floor_check.load(path)
    mat = next(m for m in j['materials'] if m['name'] == material)
    image = j['images'][j['textures'][mat['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]['name']
    return np.asarray(Image.open(os.path.join(texdir, image + '.png')).convert('RGBA'), dtype=float)


def texels(picture, uv):
    """The texels each triangle of `uv` (three corners a triangle) samples at its middle and near each corner, as glTF reads them."""
    h, w = picture.shape[:2]
    tri = uv.reshape(-1, 3, 2)
    weights = np.array([[1 / 3, 1 / 3, 1 / 3], [0.6, 0.2, 0.2], [0.2, 0.6, 0.2], [0.2, 0.2, 0.6]])
    pts = np.einsum('kc,tcd->tkd', weights, tri).reshape(-1, 2)
    x = (np.mod(pts[:, 0], 1.0) * w).astype(int) % w
    y = (np.mod(pts[:, 1], 1.0) * h).astype(int) % h
    return picture[y, x]


@pytest.mark.skipif(not ROMFS, reason='needs your own Let\'s Go files (FIRERED_LETSGO_ROMFS)')
def test_the_made_kit_reads_its_pictures_the_right_way_up(tmp_path):
    import bntx
    import gfpak
    files = gfpak.read(os.path.join(ROMFS, 'bin', 'archive', 'field', 'buildmodel.gfpak'))
    texdir = str(tmp_path / 'tex')
    for _, d in files:
        if d[:4] == b'BNTX':
            bntx.export(d, texdir)
    models = {}
    for _, d in files:
        if d[:4] == b'\x20\x00\x00\x00':
            m = kit.gfbmdl.load(d)
            models[m['bones'][0]['name'] if m['bones'] else ''] = d

    # The Strength boulder: its picture is plain stone over its top third (each row of it one even grey) and carved panels below. Every
    # corner of the boulder stands on a panel row; read as the pack counts V, half of them stood on the plain rows.
    out = str(tmp_path / 'boulder.glb')
    kit.whole_model(models['kairiki_rock'], texdir, out)
    uv = coordinates(out)['kairiki_rock03'][0]
    grey = picture_of(out, texdir, 'kairiki_rock03')[:, :, :3].mean(axis=2)
    plain = grey.std(axis=1) < 8
    assert plain[:grey.shape[0] // 4].all() and plain[grey.shape[0] // 2:].mean() < 0.05, 'the boulder picture: plain on top, carved below'
    rows = np.clip((uv[:, 1] * grey.shape[0]).astype(int), 0, grey.shape[0] - 1)
    assert plain[rows].mean() == 0, 'the boulder stands on its picture\'s plain stone (a plain block): %.2f' % plain[rows].mean()

    # The cut-out pieces: where the grass and two door panels are drawn their pictures are opaque (read as the pack counts V, the grass
    # stood 38% on clear texels and the two panels wholly).
    for name in ('enc_grass01', 'town007_door02', 'town007_door06'):
        out = str(tmp_path / (name + '.glb'))
        kit.whole_model(models[name], texdir, out)
        j, _ = floor_check.load(out)
        cut = [m['name'] for m in j['materials'] if m.get('alphaMode') == 'MASK']
        assert cut, name
        for material in cut:
            hit = (texels(picture_of(out, texdir, material), coordinates(out)[material][0])[:, 3] > 127).mean()
            assert hit >= 0.95, '%s %s: %.2f of its texels are opaque' % (name, material, hit)


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
