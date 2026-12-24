"""No field the reader hands over is dropped without a word (12-23: the maker read a material's own switches and values alone, and Let's Go keeps
them in the common block): each one the made zone's material file holds whole, and each one the game is to read changes what is made, or the
maker's NOT_WRITTEN says why not. The material is made up and read by both real readers."""
import gfbmdl
import make_materials
import make_zone
from test_make_materials import Table, flatbuffer
from test_make_zone import folder, mesh, part, read

# The names Let's Go's common blocks hold (switches, values).
SWITCHES = """AutoShadow CastShadow CloudEnable DepthTest DepthWrite DiscardEnable EmissionMap FogEnable Highlight HighlightMap LightDir_Hilight
MayaPreviewEnable NormalMap Overlay ParallaxMap ParallaxMapEnable ReceiveShadow ReflectionMap RimLight ShadowMapPrevEnable
TextureAlphaTestEnable TextureBlend TextureLight VertexColor Wireframe""".split()
VALUES = """BlendMode CullMode Emission_UV GroundBlend LightSetNo MipMapBias ParallaxTexBlendType PreMultiplieMode Priority ReflectionMap_UV
ShaderType Tex00_UV Tex01_UV Tex02_UV Tex03_UV TexAlpha TexBlendType TextureBlendType UV UVSet0 UVSet01 UV_tex0 UV_tex01 UV_tex02 UV_tex03
UVset""".split()
# A written name: the value that says something, and the one that says nothing.
PROBES = dict(DiscardEnable=(1, 0), TextureAlphaTestEnable=(1, 0), CastShadow=(0, 1), ReceiveShadow=(0, 1), NormalMap=(1, 0), RimLight=(1, 0),
              BlendMode=(5, 0), CullMode=(2, 0), Priority=(2, 0), Tex01_UV=(1, 0),
              MipMapBias=(-2, 0))


def made(tmp_path, common_switches=None, common_values=None, render=None):
    common = Table({0: [Table({0: k, 1: ('B', v)}) for k, v in (common_switches or {}).items()],
                    1: [Table({0: k, 1: ('i', v)}) for k, v in (common_values or {}).items()]})
    mat = Table({0: 'wall', 1: 'FieldObjectShader', 11: [Table({0: 'Texture01', 1: ('i', 0)}), Table({0: 'NormalMap', 1: ('i', 1)})],
                 13: [Table({0: 'RimLight_Strength', 1: ('f', 1.0)})], 20: common})
    for slot, value in (render or {}).items():
        mat[slot] = (make_materials.RENDER[slot], value)
    data = flatbuffer(Table({2: ['a', 'n'], 6: [mat]}))
    model = dict(gfbmdl.load(data), groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((100, 100), (200, 100), (100, 200)))])
    pictures = make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', a=(9, 9, 9, 255), n=(128, 128, 255, 255)))
    return read(make_zone.zone_glb(model, make_materials.settings(data), pictures, 'A', {'A': (0, 0, 4, 4)})[0])[0]['materials'][0]


def drawn_of(material):
    """What the game reads of a made material: all but the raw carry."""
    return dict(material, extras=material['extras']['lg'])


def test_every_field_reaches_the_made_material_file(tmp_path):
    raw = made(tmp_path, {k: 1 for k in SWITCHES}, {k: 1 for k in VALUES}, {k: 1 for k in make_materials.RENDER})['extras']['lg_world']
    assert sorted(raw['common']['switches']) == sorted(SWITCHES) and sorted(raw['common']['values']) == sorted(VALUES)
    assert sorted(raw['render'], key=int) == [str(k) for k in sorted(make_materials.RENDER)]


def test_every_field_is_written_for_the_game_or_named_with_why_not():
    for name in SWITCHES + VALUES:
        assert (name in PROBES) != (name in make_zone.NOT_WRITTEN), name
    for slot in make_materials.RENDER:
        named = make_zone.RENDER_NAMES.get(slot)
        assert named in PROBES or named in make_zone.NOT_WRITTEN, slot
    assert sorted(make_zone.NOT_WRITTEN) == sorted(n for n in SWITCHES + VALUES + ['shader numbers'] if n not in PROBES)
    assert all(make_zone.NOT_WRITTEN.values())


def test_every_written_field_said_in_the_common_block_changes_what_is_made(tmp_path):
    for name, (says, silent) in PROBES.items():
        kind = 'common_switches' if name in SWITCHES else 'common_values'
        a, b = made(tmp_path, **{kind: {name: says}}), made(tmp_path, **{kind: {name: silent}})
        assert drawn_of(a) != drawn_of(b), name
