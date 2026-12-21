"""BUG-3e9810ab: a Pokemon's flame is drawn where Let's Go's mask is (design/FIRE-MASK-1221.md section 3, flame_mask.py, char2glb.flame_extras).
Made-up models and pictures: no Let's Go file is needed."""
import math
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import pytest
from PIL import Image

import char2glb
import flame_mask
from gf2glb import GLB


def material(name, shader, maps=(), link=0, colors=None, values=None):
    v = dict(MatLinkID=link)
    v.update(values or {})
    return dict(name=name, shader=shader, maps=list(maps), wraps={}, switches={}, values=v, colors=colors or {})


def model(masked=True, links=(0,), gas=False):
    """A body, one core per link (the colours differ by link), and a mask per link (or a smoke mask, for the gas)."""
    names = ['body', 'b0', 'b1', 'lerp', 'm0', 'm1', 'smoke']
    mats = [material('Body', 'PokeDefaultShader')]
    for link in links:
        mats.append(material('Core%d' % link, 'PokeFireCoreShader1', [('Blend0Tex', 1), ('Blend1Tex', 2), ('LerpTex', 3)], link,
                             colors=dict(BaseColor0=(1.0, 0.1 * (link + 1), 0.0), LayerColor0=(0.9, 0.6, 0.1 * link)),
                             values=dict(Blend0UVScaleU=1.0, Blend0UVScaleV=3.0, Blend1UVScaleU=1.0, Blend1UVScaleV=3.0)))
    if masked:
        for link in links:
            mats.append(material('Mask%d' % link, 'PokeFireMaskShader1', [('Mask0Texture', 4), ('Mask1Texture', 5)], link))
    if gas:
        mats.append(material('Smoke', 'PokeSmokeMaskShader1', [('Mask0Texture', 6)], links[0]))
    return dict(materials=mats, textures=names)


@pytest.fixture
def texdir():
    with tempfile.TemporaryDirectory() as d:
        for name in ('b0', 'b1', 'lerp', 'm0', 'm1', 'smoke', 'body'):
            Image.fromarray((np.random.default_rng(1).random((8, 8, 4)) * 255).astype(np.uint8), 'RGBA').save(os.path.join(d, name + '.png'))
        yield d


def test_the_mask_material_makes_the_flame_with_its_two_pictures_and_the_cores_colours_and_scales(texdir):
    """The mask is the flame: kind 9, the core's pictures in slots 0 to 2, the two cut mask pictures in slots 4 and 5, the core's colours and scales."""
    m = model()
    mask = m['materials'][2]
    ex = char2glb.char_extras(GLB(), m, mask, texdir, None)
    assert ex is not None and ex['kind'] == char2glb.KIND_FIRE
    assert ex['tex'][3] == -1 and ex['tex'][4] >= 0 and ex['tex'][5] >= 0 and min(ex['tex'][:3]) >= 0
    assert ex['blend5'] is False
    assert ex['base_color'] == [1.0, 0.1, 0.0] and ex['deep_color'] == [0.9, 0.6, 0.0]
    assert ex['scroll'][:4] == [1.0, 3.0, 1.0, 3.0]
    assert os.path.exists(os.path.join(texdir, 'm0__cut.png')) and os.path.exists(os.path.join(texdir, 'm1__cut.png'))


def test_the_core_of_a_masked_flame_is_not_written_and_a_core_with_no_mask_stays_as_it_was(texdir):
    masked, plain = model(), model(masked=False)
    assert char2glb.char_extras(GLB(), masked, masked['materials'][1], texdir, None) is None
    ex = char2glb.char_extras(GLB(), plain, plain['materials'][1], texdir, None)
    assert ex['kind'] == char2glb.KIND_FIRE and ex['blend5'] is True and ex['tex'][4] == -1 and ex['scroll'] == [0] * 8


def test_a_mask_takes_the_core_with_its_own_link(texdir):
    m = model(links=(0, 1))
    mask1 = next(x for x in m['materials'] if x['name'] == 'Mask1')
    ex = char2glb.char_extras(GLB(), m, mask1, texdir, None)
    assert ex['base_color'] == [1.0, 0.2, 0.0] and ex['deep_color'] == [0.9, 0.6, 0.1]


def tube(turns=24, rows=4):
    """A tube round the y axis, radius 1, u = angle over a turn (the last column repeats the first position with u 1.0, the seam), v = height."""
    pos, uv, faces = [], [], []
    for r in range(rows + 1):
        for c in range(turns + 1):
            a = 2 * math.pi * c / turns
            pos.append((math.cos(a), r / rows, math.sin(a)))
            uv.append((c / turns, r / rows))
    w = turns + 1
    for r in range(rows):
        for c in range(turns):
            a, b, d, e = r * w + c, r * w + c + 1, (r + 1) * w + c, (r + 1) * w + c + 1
            faces += [a, b, d, b, e, d]
    return pos, uv, faces


def test_each_mask_corner_takes_the_shells_uv_at_its_nearest_point_and_no_triangle_smears_across_the_seam():
    spos, suv, sfaces = tube()
    # A mask card through the tube's axis-side wall at height 0.5, a little outside it, straddling the seam at angle 0 (x = 1, z = 0).
    mpos = [(1.05, 0.25, -0.05), (1.05, 0.75, -0.05), (1.05, 0.5, 0.05)]
    uv1 = flame_mask.carry_core_uv(mpos, [0, 1, 2], spos, suv, sfaces, True, True)
    assert len(uv1) == 3
    for (u, v), want in zip(uv1, (0.25, 0.75, 0.5)):
        assert abs(v - want) < 0.02, 'a corner takes its height as v: %r' % (uv1,)
    us = [u for u, _ in uv1]
    assert max(us) - min(us) < 0.5, 'the corners lie within half a turn: %r' % (us,)
    # Without a repeating axis nothing is added: the same triangle may span the seam.
    flat = flame_mask.carry_core_uv(mpos, [0, 1, 2], spos, suv, sfaces, False, False)
    assert all(abs(a[0] - b[0]) < 1.0 + 1e-9 for a in flat for b in flat) and any(abs(a[0] - b[0]) > 0.5 for a in flat for b in flat)


def test_a_mask_picture_is_its_alpha_where_that_varies_else_its_brightness():
    rgba = np.zeros((2, 2, 4), dtype=np.uint8)
    rgba[..., 3] = [[0, 255], [255, 255]]
    rgba[..., :3] = 90
    assert flame_mask.cut_channel(rgba).tolist() == [[0, 255], [255, 255]]
    rgba[..., 3] = 255
    rgba[0, 0, :3] = (30, 60, 90)
    assert flame_mask.cut_channel(rgba).tolist() == [[60, 90], [90, 90]]


def test_a_mask_picture_the_export_did_not_write_raises_naming_the_model_and_the_material(texdir):
    os.remove(os.path.join(texdir, 'm0.png'))
    m = model()
    char2glb.CURRENT_PACK = 'pm0004_00'
    with pytest.raises(ValueError) as e:
        char2glb.char_extras(GLB(), m, m['materials'][2], texdir, None)
    assert 'pm0004_00' in str(e.value) and 'Mask0' in str(e.value)


def test_the_measures_count_the_same_groups_as_before(texdir):
    """The height, envelope and portrait measures follow `drawn` and the stand floor `char_extras_drawn`: the shell in, the mask out, as before."""
    m = model()
    assert char2glb.char_extras_drawn(m['materials'][1], m) is True
    assert char2glb.char_extras_drawn(m['materials'][2], m) is False


def test_the_gas_stays_the_mask_is_drawn_and_the_fill_is_not(texdir):
    m = model(masked=False, gas=True)
    smoke, core = m['materials'][2], m['materials'][1]
    assert char2glb.char_extras(GLB(), m, smoke, texdir, None)['kind'] == char2glb.KIND_GAS
    assert char2glb.char_extras(GLB(), m, core, texdir, None) is None
    assert not flame_mask.is_masked_flame(m)


def test_the_mask_primitive_is_written_one_vertex_a_corner_with_the_core_uv_as_the_second_set(texdir):
    spos, suv, sfaces = tube()
    m = model()
    m['groups'] = [dict(bone=0, mesh=0, layer=0), dict(bone=0, mesh=1, layer=0)]
    n = len(spos)
    shell_cols = {0: [p + (0.0,) for p in spos], 3: list(suv)}
    # decode_vertices reads packed meshes; the shell is given to flame_shell through a monkeypatched reader.
    real = char2glb.decode_vertices
    char2glb.decode_vertices = lambda mesh: (n, shell_cols)
    try:
        m['meshes'] = [dict(polys=[dict(material=1, faces=sfaces)]), dict(polys=[dict(material=2, faces=[0, 1, 2])])]
        g = GLB()
        pos = [(1.05, 0.25, -0.05), (1.05, 0.75, -0.05), (1.05, 0.5, 0.05)]
        attrs = char2glb.write_flame_mask(g, m['materials'][2], m, texdir, None, dict(faces=[0, 1, 2]), pos, [(1, 0, 0)] * 3, [(0.1, 0.2)] * 3, None, None, True)
    finally:
        char2glb.decode_vertices = real
    assert set(attrs) == {'POSITION', 'NORMAL', 'TEXCOORD_0', 'TEXCOORD_1'}
    assert all(g.j['accessors'][i]['count'] == 3 for i in attrs.values())
