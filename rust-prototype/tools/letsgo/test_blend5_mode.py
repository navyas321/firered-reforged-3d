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
        assert kit.blend5_mode(whole, [tri(0.0, 1.0)], [FULL]) == 'opaque'
        assert kit.blend5_mode(cut, [tri(0.0, 1.0)], [FULL]) == 'mask'
        assert kit.blend5_mode(soft, [tri(0.0, 1.0)], [FULL]) == 'blend'
        assert kit.blend5_mode(None, [tri(0.0, 1.0)], [FULL]) == 'opaque', 'no picture: nothing to see through'


def test_the_picture_is_read_from_the_bottom_over_the_area_the_triangles_cover():
    """Rows 4..7 (the bottom half) are empty. Raw V counts from the bottom: V 0..0.4 lies on the empty bottom half, V 0.6..1 on the full top half."""
    with tempfile.TemporaryDirectory() as d:
        p = picture(d, 'half', [255, 255, 255, 255, 0, 0, 0, 0])
        assert kit.blend5_mode(p, [tri(0.6, 1.0)], [FULL]) == 'opaque', 'only the top half: whole'
        assert kit.blend5_mode(p, [tri(0.0, 0.4)], [FULL]) == 'mask', 'only the bottom half: empty'
        assert kit.blend5_mode(p, [tri(0.0, 1.0), tri(0.6, 1.0)], [FULL, FULL]) == 'mask'


def test_the_vertex_alpha_counts_with_the_pictures():
    with tempfile.TemporaryDirectory() as d:
        whole = picture(d, 'whole', [255] * 8)
        assert kit.blend5_mode(whole, [tri(0.0, 1.0)], [[0.7, 0.7, 0.7]]) == 'blend', 'a picture that is full under a vertex alpha of 0.7 is seen through'
        assert kit.blend5_mode(whole, [tri(0.0, 1.0)], [[0.0, 0.0, 0.0]]) == 'mask'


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


# ---- per triangle (a BLEND primitive writes no depth: a cupboard's wood must not be drawn in triangle order) ----

def written_many(tris_spec, picture_alpha, rule=True, name='bm_shelf12_02'):
    """Several triangles of one BlendMode 5 material, each (uv triangle, vertex alpha, x offset), written as a piece: (glb json, bin, start of the bin chunk)."""
    mat = dict(name=name, shader='FieldObjectShader_room', maps=[], wraps={}, switches={}, values={'BlendMode': 5}, colors={})
    m = dict(textures=[], shaders=[], material_names=[], materials=[mat], groups=[], meshes=[], bones=[])
    tris = []
    for uv, alpha, dx in tris_spec:
        cols = {0: [(dx, 0.0, 0.0), (dx + 1.0, 0.0, 0.0), (dx, 1.0, 0.0)], 3: uv, 7: [(255, 255, 255, int(alpha * 255))] * 3}
        tris.append((0, (0, 1, 2), cols, [(0.0, 0.0, 1.0)] * 3))
    with tempfile.TemporaryDirectory() as d:
        orig = (kit.tex_name, kit.choose)
        kit.tex_name = lambda *a, **k: 'pic'
        kit.choose = lambda *a, **k: ('PLAIN', None)
        picture(d, 'pic', picture_alpha)
        out = os.path.join(d, 'p.glb')
        try:
            kit.piece_from_tris(m, d, tris, out, (0, 0, 0), blend_rule=rule)
        finally:
            kit.tex_name, kit.choose = orig
        raw = open(out, 'rb').read()
    n = struct.unpack_from('<I', raw, 12)[0]
    return json.loads(raw[20:20 + n]), raw[20 + n + 8:]


def prim_positions(j, blob, prim):
    acc = j['accessors'][prim['attributes']['POSITION']]
    bv = j['bufferViews'][acc['bufferView']]
    off = bv.get('byteOffset', 0) + acc.get('byteOffset', 0)
    return list(struct.unpack_from('<%df' % (acc['count'] * 3), blob, off))


WOOD = [(0.0, 0.7), (1.0, 0.7), (0.5, 1.0)]      # raw V 0.7 to 1: the picture's top rows (full)
PANE = [(0.0, 0.0), (1.0, 0.0), (0.5, 0.3)]      # raw V 0 to 0.3: the bottom rows (alpha 0.39)
HALF = [255, 255, 255, 255, 100, 100, 100, 100]


def test_a_cupboard_with_one_pane_gives_two_primitives_the_wood_opaque_as_before_and_the_pane_blended():
    j, blob = written_many([(WOOD, 1.0, 0.0), (PANE, 1.0, 5.0), (WOOD, 1.0, 10.0)], HALF)
    prims = j['meshes'][0]['primitives']
    assert len(prims) == 2
    wood, pane = (j['materials'][p['material']] for p in prims)
    assert 'alphaMode' not in wood and pane['alphaMode'] == 'BLEND'
    assert wood['name'] == pane['name'] == 'bm_shelf12_02', 'the same name: the animation sidecar finds a material by it'
    assert wood['extras'] == pane['extras'] and wood['pbrMetallicRoughness'] == pane['pbrMetallicRoughness'], 'the same picture and extras'
    assert [j['accessors'][p['indices']]['count'] for p in prims] == [6, 3], 'two wood triangles, one pane; none lost'
    assert [round(x / kit.S, 3) for x in prim_positions(j, blob, prims[1])] == [5.0, 0.0, 0.0, 6.0, 0.0, 0.0, 5.0, 1.0, 0.0], 'the pane triangle itself'
    # the wood's primitive is what it was: the file made from the wood triangles alone, with no rule at all
    j0, blob0 = written_many([(WOOD, 1.0, 0.0), (WOOD, 1.0, 10.0)], HALF, rule=False)
    p0 = j0['meshes'][0]['primitives'][0]
    assert prim_positions(j, blob, prims[0]) == prim_positions(j0, blob0, p0)
    assert j['materials'][prims[0]['material']] == j0['materials'][p0['material']]


def test_a_material_with_no_full_triangle_is_one_primitive_and_one_with_only_full_ones_is_unchanged():
    j, _ = written_many([(PANE, 1.0, 0.0), (PANE, 1.0, 5.0)], HALF)
    prims = j['meshes'][0]['primitives']
    assert len(prims) == 1 and j['materials'][prims[0]['material']]['alphaMode'] == 'BLEND' and len(j['materials']) == 1
    j, _ = written_many([(WOOD, 1.0, 0.0)], HALF)
    assert len(j['meshes'][0]['primitives']) == 1 and 'alphaMode' not in j['materials'][0]


def test_a_cut_out_rest_is_a_mask_primitive():
    cut = [255, 255, 255, 255, 0, 0, 0, 0]
    j, _ = written_many([(WOOD, 1.0, 0.0), (PANE, 1.0, 5.0)], cut)
    prims = j['meshes'][0]['primitives']
    assert len(prims) == 2 and j['materials'][prims[1]['material']]['alphaMode'] == 'MASK'
