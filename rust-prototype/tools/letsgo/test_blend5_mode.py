"""see-through-solid (1.3.0): a room piece's BlendMode 5 material is written as its picture is drawn, not by its name: whole picture = as before, only full and empty =
a cut-out (MASK), anything between = see-through (BLEND). The picture is read from the bottom (V -> 1 - V) times the vertex alpha, over the area the triangles cover.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_blend5_mode.py"""
import json
import os
import struct
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_kit as kit  # noqa: E402
import gf2glb  # noqa: E402

PIL = pytest.importorskip('PIL.Image')


def picture(d, name, alpha_rows):
    """A 8 x 8 picture whose row r (0 = top) has alpha alpha_rows[r]."""
    from PIL import Image
    img = Image.new('RGBA', (8, 8))
    for r, a in enumerate(alpha_rows):
        for c in range(8):
            img.putpixel((c, r), (255, 255, 255, a))
    path = os.path.join(d, name + '.png')
    img.save(path)
    return path


def tri(v0, v1):
    """A triangle spanning raw V v0..v1 (V counted from the bottom), U 0..1."""
    return [(0.0, v0), (1.0, v0), (0.5, v1)]


FULL = [1.0, 1.0, 1.0]


def test_a_picture_full_over_the_triangles_is_opaque_only_full_and_empty_is_a_mask_anything_between_is_a_blend():
    with tempfile.TemporaryDirectory() as d:
        whole = picture(d, 'whole', [255] * 8)
        cut = picture(d, 'cut', [255, 255, 255, 255, 0, 0, 0, 0])
        soft = picture(d, 'soft', [255, 255, 255, 255, 120, 120, 120, 120])
        assert kit.blend5_mode({}, whole, [tri(0.0, 1.0)], [FULL]) == 'opaque'
        assert kit.blend5_mode({}, cut, [tri(0.0, 1.0)], [FULL]) == 'mask'
        assert kit.blend5_mode({}, soft, [tri(0.0, 1.0)], [FULL]) == 'blend'
        assert kit.blend5_mode({}, None, [tri(0.0, 1.0)], [FULL]) == 'opaque', 'no picture: nothing to see through'


def test_the_picture_is_read_from_the_bottom_over_the_area_the_triangles_cover():
    """Rows 4..7 (the bottom half) are empty. Raw V counts from the bottom: V 0..0.4 lies on the empty bottom half, V 0.6..1 on the full top half."""
    with tempfile.TemporaryDirectory() as d:
        p = picture(d, 'half', [255, 255, 255, 255, 0, 0, 0, 0])
        assert kit.blend5_mode({}, p, [tri(0.6, 1.0)], [FULL]) == 'opaque', 'only the top half: whole'
        assert kit.blend5_mode({}, p, [tri(0.0, 0.4)], [FULL]) == 'mask', 'only the bottom half: empty'
        assert kit.blend5_mode({}, p, [tri(0.0, 1.0), tri(0.6, 1.0)], [FULL, FULL]) == 'mask'


def test_the_vertex_alpha_counts_with_the_pictures():
    with tempfile.TemporaryDirectory() as d:
        whole = picture(d, 'whole', [255] * 8)
        assert kit.blend5_mode({}, whole, [tri(0.0, 1.0)], [[0.7, 0.7, 0.7]]) == 'blend', 'a picture that is full under a vertex alpha of 0.7 is seen through'
        assert kit.blend5_mode({}, whole, [tri(0.0, 1.0)], [[0.0, 0.0, 0.0]]) == 'mask'


def written(shader, kind_values, blend, uv, alpha, picture_alpha, rule=True, name='bm_shelf12_02'):
    """One BlendMode `blend` triangle of a made-up model, written as a piece; returns its material as the GLB says it."""
    from gf2glb import GLB  # noqa: F401
    mat = dict(name=name, shader=shader, maps=[], wraps={}, switches={}, values={'BlendMode': blend}, colors={})
    m = dict(textures=[], shaders=[], material_names=[], materials=[mat], groups=[], meshes=[], bones=[])
    cols = {0: [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)], 3: uv, 7: [(255, 255, 255, int(alpha * 255))] * 3}
    nrm = [(0.0, 0.0, 1.0)] * 3
    with tempfile.TemporaryDirectory() as d:
        orig = (kit.tex_name, kit.choose)
        kit.tex_name = lambda *a, **k: 'pic'
        kit.choose = lambda *a, **k: ('PLAIN', None)
        picture(d, 'pic', picture_alpha)
        out = os.path.join(d, 'p.glb')
        try:
            kit.piece_from_tris(m, d, [(0, (0, 1, 2), cols, nrm)], out, (0, 0, 0), blend_rule=rule)
        finally:
            kit.tex_name, kit.choose = orig
        raw = open(out, 'rb').read()
    n = struct.unpack_from('<I', raw, 12)[0]
    return json.loads(raw[20:20 + n])['materials'][0]


def test_the_piece_writer_uses_the_rule_for_a_plain_blend_five_material_of_a_room_and_not_for_the_rest(monkeypatch):
    uv = [(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)]
    half = [255, 255, 255, 255, 0, 0, 0, 0]
    got = written('FieldObjectShader_room', None, 5, uv, 1.0, half)
    assert got.get('alphaMode') == 'MASK', got
    got = written('FieldObjectShader_room', None, 5, uv, 0.7, [255] * 8)
    assert got.get('alphaMode') == 'BLEND', got
    got = written('FieldObjectShader_room', None, 5, uv, 1.0, [255] * 8)
    assert 'alphaMode' not in got, 'full everywhere: written as before'
    assert 'alphaMode' not in written('FieldObjectShader_room', None, 5, uv, 1.0, half, rule=False), 'a kit piece keeps today\'s writing'
    assert 'alphaMode' not in written('FieldObjectShader_room', None, 0, uv, 0.7, half), 'only BlendMode 5'
    assert written('FieldObjectShader_room', None, 5, uv, 0.5, [255] * 8, name='glass01_x').get('alphaMode') == 'BLEND', 'glass is covered by the same rule'


def test_the_rooms_writer_asks_for_the_rule_and_the_row_names_the_rooms():
    here = os.path.dirname(os.path.abspath(__file__))
    assert 'blend_rule=True' in open(os.path.join(here, 'import_letsgo_rooms.py'), encoding='utf-8').read()
    row = json.load(open(os.path.join(here, '..', '..', '..', 'installer', 'recipes', 'letsgo_rooms', 'room-pieces-drawn-as-their-picture-is.json'), encoding='utf-8'))
    assert row['at'] == '1.3.0' and 'PalletTown_ProfessorOaksLab' in row['areas'] and 'SilphCo_9F' in row['areas'] and 'PokemonMansion_1F' not in row['areas']
