"""Every material setting comes through (design section 9a). The model is made up: no Let's Go data."""
import struct

import pytest

import make_materials

# The settings Let's Go's field shaders set (their names alone), by where the material keeps them.
MAPS = """BlendTex BorderTex CliffTex01 DepthBuffer EmissionMap GrassBlendTex GrassTex01 GrassTex02 GroundTex01 GroundTex02 HighlightMap
HightlightMap Hilight LightMask_uv1 LightProjMap Mask_texture NormalMap ParallaxMap ParallaxTexture01 Reflection_tex Rock_tex ShadowToonTable
Texture01 Texture02 Texture03 TextureMap01 TextureMap02 WaterLightTex01 WaterLightTex02 WaterNetTex01 WaterNetTex02 alpha01 green_blend
green_hikari lightToonTable light_line sky_tex""".split()
SWITCHES = """AutoShadow CastShadow CloudEnable DepthTest DepthWrite DiscardEnable EmissionMap FogEnable Highlight HighlightMap LightDir_Hilight
NormalMap Overlay ParallaxMap ParallaxMapEnable ReceiveShadow ReflectionMap RimLight ShadowMapPrevEnable SkipMainRendering
TextureAlphaTestEnable TextureBlend TextureLight VertexColor""".split()
VALUES = """BlendMode Camera_Light CullMode DiscardValuie Emission_UV Emissive_Intensity GroundBlend HighrightMap_Val Hilight_Strength Intensity
LightDir_Max LightDir_Min LightProjMapColorPow LightProjMapScaleU LightProjMapScaleV LightSetNo Max Min MipMapBias OnGameAlpha OnGameColorVal
ParallaxScale ParallaxScale1 PreMultiplieMode Priority ReflectionMap_UV Reflection_Level Reflection_tex_size RimLight_Max RimLight_Min
RimLight_Strength ShadowBias ShadowDisappear ShadowSampingScale Shadow_Max Shadow_Min Shadow_Strangth Strangth Strength Tex00_Scale_U
Tex00_Scale_V Tex01_Rotate Tex01_Scale_U Tex01_Scale_V Tex01_Translate_U Tex01_Translate_V Tex01_UV Tex02_Rotate Tex02_Scale_U Tex02_Scale_V
Tex02_Translate_U Tex02_Translate_V Tex02_UV Tex03_Scale_U Tex03_Scale_V Tex03_UV TexAlpha TexBlendType TextureBlendType Transparent UVSet01
UV_tex02 UV_tex03 scroll_U scroll_V tex01_U tex01_V tex02_U tex02_V tex03_U tex03_V""".split()
COLORS = """Alpha_light Base_Color1 Base_Color2 Color Color01 Color02 DirlightColor EmissionColor GreenColor LightColor OnGameColor RimColor
ShadowColor Shadow_Color WaterLight_Color WaterNetTex01_Color WaterNetTex02_Color lightColor rimColor02""".split()


class Table(dict):
    """{slot: value}; a value is ('B' | 'i' | 'I' | 'f' | 'fff', x), a str, a Table, or a list of Tables or strs."""


def flatbuffer(root):
    out = bytearray(4)

    def place(node):
        if isinstance(node, str):
            at = len(out)
            out.extend(struct.pack('<I', len(node)) + node.encode() + b'\0')
            return at
        if isinstance(node, list):
            at = len(out)
            out.extend(struct.pack('<I', len(node)) + bytes(4 * len(node)))
            for k, item in enumerate(node):
                hole = at + 4 + 4 * k
                struct.pack_into('<I', out, hole, place(item) - hole)
            return at
        body, fields, holes = bytearray(4), {}, []
        for slot, value in node.items():
            fields[slot] = len(body)
            if isinstance(value, tuple):
                kind, x = value
                body.extend(struct.pack('<' + kind, *(x if kind == 'fff' else (x,))))
            else:
                holes.append((len(body), value))
                body.extend(bytes(4))
        count = max(node, default=-1) + 1
        vtable = struct.pack('<%dH' % (2 + count), 4 + 2 * count, len(body), *[fields.get(i, 0) for i in range(count)])
        start = len(out)
        out.extend(vtable)
        at = len(out)
        struct.pack_into('<i', body, 0, at - start)
        out.extend(body)
        for where, child in holes:
            struct.pack_into('<I', out, at + where, place(child) - (at + where))
        return at

    struct.pack_into('<I', out, 0, place(root))
    return bytes(out)


def material(**more):
    params = Table({1: ('I', 1), 2: ('I', 3), 4: ('f', 1.0), 5: ('f', -2.0)})
    t = Table({0: 'wall', 1: 'FieldObjectShader', 2: ('i', 3), 3: ('B', 1), 8: ('i', 7), 9: ('i', -1), 18: ('B', 1),
               11: [Table({0: name, 1: ('i', k % 2), 2: params}) for k, name in enumerate(MAPS)],
               12: [Table({0: name, 1: ('B', k % 2)}) for k, name in enumerate(SWITCHES)],
               13: [Table({0: name, 1: ('f', float(k))}) for k, name in enumerate(VALUES)],
               14: [Table({0: name, 1: ('fff', (k, 0.5, 1.0))}) for k, name in enumerate(COLORS)],
               20: Table({0: [Table({0: 'FogEnable', 1: ('B', 1)})], 1: [Table({0: 'LightSetNo', 1: ('i', 2)})]})})
    for slot, value in more.items():
        t[int(slot.lstrip('s'))] = value
    return t


def model(*materials):
    return flatbuffer(Table({2: ['floor_a', 'wall_a'], 6: list(materials)}))


def test_every_setting_comes_through():
    m, = make_materials.settings(model(material()))
    assert [p['slot'] for p in m['maps']] == MAPS
    assert [p['picture'] for p in m['maps'][:3]] == ['floor_a', 'wall_a', 'floor_a']
    assert m['maps'][0]['sampler'] == {'1': 1, '2': 3, '4': 1.0, '5': -2.0}
    assert m['switches'] == {name: bool(k % 2) for k, name in enumerate(SWITCHES)}      # a switch that is off is carried as off
    assert m['values'] == {name: float(k) for k, name in enumerate(VALUES)}
    assert m['colors'] == {name: [float(k), 0.5, 1.0] for k, name in enumerate(COLORS)}
    assert m['render'] == {'2': 3, '3': 1, '8': 7, '9': -1, '18': 1}
    assert m['common'] == {'switches': {'FogEnable': True}, 'values': {'LightSetNo': 2}}


def test_a_field_the_maker_does_not_know_stops_the_make_and_is_named():
    with pytest.raises(ValueError, match='material wall .* slot 19'):
        make_materials.settings(model(material(s19=('i', 1))))
