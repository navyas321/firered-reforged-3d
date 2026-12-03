"""S-18: a grass card whose shape is its own alpha picture (Let's Go's FieldGrassShader05 cuts a tuft out of 'alpha01') is baked
with that alpha; a material without such a picture is untouched. Made-up pictures only: no game file."""
import os
import sys
import tempfile

from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402


def _folder():
    d = tempfile.mkdtemp()
    ground = Image.new('RGB', (8, 8), (100, 180, 60))
    ground.save(os.path.join(d, 'ground.png'))
    sprite = Image.new('RGBA', (8, 8), (0, 0, 0, 0))
    for x in range(2, 6):
        for y in range(2, 8):
            sprite.putpixel((x, y), (60, 20 + 20 * (7 - y), 10, 255))     # lighter at the top, dark at the foot
    sprite.save(os.path.join(d, 'tuft.png'))
    return d


def _model(shader, maps):
    return dict(textures=['ground', 'tuft']), dict(shader=shader, maps=maps)


def test_the_card_takes_its_shape_from_the_alpha_picture():
    d = _folder()
    m, mat = _model('FieldGrassShader05', [('TextureMap01', 0), ('alpha01', 1)])
    name = gf2glb.decoration_texture(m, mat, d)
    assert name == 'ground__tuft__decor'
    out = Image.open(os.path.join(d, name + '.png'))
    assert out.mode == 'RGBA'
    assert out.getpixel((0, 0))[3] == 0                         # outside the tuft: clear
    assert out.getpixel((3, 4))[3] == 255                       # inside: solid
    assert out.getpixel((3, 2))[1] > out.getpixel((3, 7))[1]    # light at the top, dark at the foot
    assert out.getpixel((3, 2))[1] > out.getpixel((3, 2))[0]    # in the grass's own colour (green over red)


def test_a_material_without_an_alpha_picture_is_untouched():
    d = _folder()
    for shader, maps in (('FieldGrassShader05', [('TextureMap01', 0)]), ('FieldGrassShader02', [('TextureMap01', 0), ('alpha01', 1)]),
                         ('FieldGroundShader01', [('GrassTex01', 0)])):
        m, mat = _model(shader, maps)
        assert gf2glb.decoration_texture(m, mat, d) is None


def test_a_face_turned_into_ground_finds_the_nearest_ground_material_and_weight():
    m = dict(materials=[dict(shader='FieldCliffShader01'), dict(shader='FieldGroundShader01'), dict(shader='FieldGroundShader01')])
    mesh = dict(polys=[dict(material=0, faces=[0, 1, 2]), dict(material=1, faces=[3, 4, 5]), dict(material=2, faces=[6, 7, 8])])
    xs = [(0, 0)] * 3 + [(100, 100)] * 3 + [(5000, 5000)] * 3
    cols = {0: [(x, 0.0, z) for x, z in xs]}
    weight = [0.0] * 3 + [1.0] * 3 + [0.0] * 3
    near = gf2glb._ground_lookup(m, mesh, cols, weight)
    assert near(90, 120) == (1, 1.0)
    assert near(4900, 5100) == (2, 0.0)
    assert gf2glb._ground_lookup(dict(materials=[dict(shader='FieldCliffShader01')]), dict(polys=[dict(material=0, faces=[0])]), cols, weight)(1, 1) is None


def test_a_blended_card_takes_its_shape_from_its_mask_picture_and_its_colour_from_the_other():
    d = tempfile.mkdtemp()
    Image.new('RGBA', (8, 8), (200, 160, 90, 255)).save(os.path.join(d, 'soil.png'))
    mask = Image.new('RGBA', (8, 8), (255, 255, 255, 0))
    for x in range(2, 6):
        for y in range(2, 6):
            mask.putpixel((x, y), (255, 255, 255, 200))
    mask.save(os.path.join(d, 'rim.png'))
    m = dict(textures=['rim', 'soil'])
    mat = dict(shader='FieldGrassShader02', values=dict(BlendMode=5), maps=[('green_hikari', 0), ('TextureMap01', 1)])
    name = gf2glb._masked_blend_texture(m, mat, d)
    out = Image.open(os.path.join(d, name + '.png'))
    assert out.getpixel((0, 0))[3] == 0 and out.getpixel((3, 3))[3] == 200
    assert out.getpixel((3, 3))[:3] == (200, 160, 90)
    assert gf2glb.decoration_texture(m, dict(mat, values=dict(BlendMode=0)), d) is None      # only the soft-edged kind


def test_bl3289_a_cut_card_takes_its_shape_from_its_atlas_counted_from_the_bottom():
    d = tempfile.mkdtemp()
    Image.new('RGBA', (8, 8), (100, 180, 60, 255)).save(os.path.join(d, 'grass.png'))
    atlas = Image.new('RGBA', (8, 8), (255, 255, 255, 0))
    for x in range(8):
        atlas.putpixel((x, 1), (255, 255, 255, 255))             # one row of the shape, near the picture's top
    atlas.save(os.path.join(d, 'flowers.png'))
    m = dict(textures=['flowers', 'grass'])
    mat = dict(shader='FieldGrassShader02', switches=dict(DiscardEnable=True), values=dict(BlendMode=0, UVSet01=1),
               maps=[('green_hikari', 0), ('TextureMap01', 1)])
    for shader in ('FieldGrassShader01', 'FieldGrassShader02'):
        assert gf2glb.decoration_texture(m, dict(mat, shader=shader), d) == 'grass__flowers__cards'
    out = Image.open(os.path.join(d, 'grass__flowers__cards.png'))
    assert out.getpixel((3, 6)) == (100, 180, 60, 255)           # the atlas upside down, in the grass's colour
    assert out.getpixel((3, 1))[3] == 0                          # and clear where the card has no shape
    assert gf2glb.decoration_texture(m, dict(mat, switches={}), d) is None
    assert gf2glb.decoration_texture(m, dict(mat, shader='FieldGroundShader01'), d) is None
    # A card whose own picture has its shape keeps it.
    Image.new('RGBA', (8, 8), (100, 180, 60, 0)).save(os.path.join(d, 'grass.png'))
    assert gf2glb.decoration_texture(m, mat, d) is None
