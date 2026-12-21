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


def test_a_shader_05_tuft_is_baked_counted_from_the_bottom():
    # GRASS-TUFTS D: the cards name their tuft counted from the picture's BOTTOM (second coordinates), so the bake is turned upside down,
    # in the ground picture's mean colour (Let's Go colours the tuft with the ground's own pictures); the old reading (not turned, shaded by
    # the atlas's own green: its black row came out as one more dark shape) is replaced by this one.
    d = _folder()
    m, mat = _model('FieldGrassShader05', [('TextureMap01', 0), ('alpha01', 1)])
    name = gf2glb.decoration_texture(m, mat, d)
    assert name == 'ground__tuft__tufts'
    out = Image.open(os.path.join(d, name + '.png'))
    assert out.mode == 'RGBA'
    assert out.getpixel((3, 0))[3] == 255 and out.getpixel((3, 7))[3] == 0     # solid at the top of the sprite's bottom row, clear where its top row was empty
    assert out.getpixel((0, 0))[3] == 0                                        # outside the tuft: clear
    solid = [out.getpixel((x, y))[:3] for x in range(8) for y in range(8) if out.getpixel((x, y))[3] == 255]
    assert solid and all(c == (100, 180, 60) for c in solid), 'every solid pixel is the ground picture mean colour, whatever the tuft picture own colour'


def test_a_shader_04_tuft_takes_its_shape_from_its_atlas_counted_from_the_bottom():
    d = tempfile.mkdtemp()
    atlas = Image.new('RGBA', (8, 8), (130, 200, 80, 0))
    for x in range(8):
        atlas.putpixel((x, 1), (130, 200, 80, 255))             # solid in row 1 only (near the picture's top)
    atlas.save(os.path.join(d, 'tufts.png'))
    m = dict(textures=['tufts'])
    mat = dict(shader='FieldGrassShader04', switches=dict(DiscardEnable=True), values={}, maps=[('Texture01', 0)])
    assert gf2glb.decoration_texture(m, mat, d) == 'tufts__tufts'
    out = Image.open(os.path.join(d, 'tufts__tufts.png'))
    assert out.getpixel((3, 6)) == (130, 200, 80, 255), 'the atlas own colour and alpha, upside down: solid in row 6'
    assert out.getpixel((3, 1))[3] == 0, 'clear in row 1'
    assert gf2glb.decoration_texture(m, dict(mat, switches={}), d) is None, 'no discard switch: not a cut card'
    Image.new('RGBA', (8, 8), (130, 200, 80, 255)).save(os.path.join(d, 'tufts.png'))
    assert gf2glb.decoration_texture(m, mat, d) is None, 'an atlas with no alpha has no shape to cut'


def test_a_bake_read_by_the_second_set_needs_one():
    for name in ('a__b__cards', 'a__tufts', 'a__b__tufts'):
        assert gf2glb.reads_second_set(name), name
    for name in ('a__b__mask', 'grass01_com', 'a__b__decor'):
        assert not gf2glb.reads_second_set(name), name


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


def _tiny_glb(path, pngs, materials, prims):
    """A small .glb written by hand: `pngs` {name: bytes} (image + texture each, in order), `materials` (json dicts), `prims`
    [(material index, positions, uv0, uv1)]."""
    import json
    import struct
    binary = bytearray()
    views, accs = [], []

    def view(b):
        while len(binary) % 4:
            binary.append(0)
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=len(b)))
        binary.extend(b)
        return len(views) - 1

    def acc(values, kind, n):
        flat = [c for v in values for c in v]
        accs.append(dict(bufferView=view(struct.pack('<%df' % len(flat), *flat)), componentType=5126, count=len(values), type=kind))
        return len(accs) - 1
    images = [dict(name=n, bufferView=view(b), mimeType='image/png') for n, b in pngs.items()]
    primitives = [dict(attributes=dict(POSITION=acc(p, 'VEC3', 3), TEXCOORD_0=acc(u0, 'VEC2', 2), TEXCOORD_1=acc(u1, 'VEC2', 2)), material=mi) for mi, p, u0, u1 in prims]
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binary))], bufferViews=views, accessors=accs, images=images,
             samplers=[dict(magFilter=9729)], textures=[dict(source=i, sampler=0) for i in range(len(images))], materials=materials,
             meshes=[dict(primitives=primitives)], nodes=[dict(mesh=0)], scenes=[dict(nodes=[0])], scene=0)
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    while len(binary) % 4:
        binary.append(0)
    blob = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(binary)) + struct.pack('<II', len(js), 0x4E4F534A) + js
    blob += struct.pack('<II', len(binary), 0x004E4942) + bytes(binary)
    open(path, 'wb').write(blob)


def _read_glb(path):
    import json
    import struct
    d = open(path, 'rb').read()
    n = struct.unpack_from('<I', d, 12)[0]
    return json.loads(d[20:20 + n]), d


def test_a_released_file_gets_its_cards_cut():
    import io
    d = tempfile.mkdtemp()
    ground = Image.new('RGBA', (8, 8), (100, 180, 60, 255))
    ground.save(os.path.join(d, 'ground.png'))
    atlas = Image.new('RGBA', (8, 8), (130, 200, 80, 0))
    for x in range(8):
        atlas.putpixel((x, 1), (130, 200, 80, 255))
    atlas.save(os.path.join(d, 'tuft.png'))
    flowers = Image.new('RGBA', (8, 8), (255, 255, 255, 0))
    for x in range(8):
        flowers.putpixel((x, 1), (255, 255, 255, 255))
    flowers.save(os.path.join(d, 'flowers.png'))
    png = lambda im: (lambda b: (im.save(b, 'PNG'), b.getvalue())[1])(io.BytesIO())
    pngs = {'tuft': png(atlas), 'ground': png(ground), 'flowers': png(flowers)}

    def lg(kind, shader, tex0):
        return dict(lg=dict(kind=kind, shader=shader, tex=[tex0, -1, -1, -1, -1, -1], discard=0.5))
    base = lambda i: dict(baseColorTexture=dict(index=i))
    materials = [
        dict(name='grass_s03|tuft', pbrMetallicRoughness=base(0), doubleSided=True, alphaMode='MASK', extras=lg(0, 'FieldGrassShader04', 0)),
        dict(name='grass01_com_001|ground', pbrMetallicRoughness=base(1), doubleSided=True, alphaMode='MASK', extras=lg(4, 'FieldGrassShader02', 1)),
        dict(name='grass01_com|ground', pbrMetallicRoughness=base(1), extras=lg(1, 'FieldGroundShader01', 1)),
    ]
    quad = [(0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)]
    uv0 = [(0.0, 0.0), (0.1, 0.0), (0.1, 0.1), (0.0, 0.1)]
    uv1 = [(0.25, 0.5), (0.5, 0.5), (0.5, 0.75), (0.25, 0.75)]
    path = os.path.join(d, 'released.glb')
    _tiny_glb(path, pngs, materials, [(0, quad, uv0, uv1), (1, quad, uv0, uv1), (2, quad, uv0, uv0)])
    m = dict(textures=['tuft', 'ground', 'flowers'], materials=[
        dict(name='grass_s03', shader='FieldGrassShader04', switches=dict(DiscardEnable=True), values={}, maps=[('Texture01', 0)]),
        dict(name='grass01_com_001', shader='FieldGrassShader02', switches=dict(DiscardEnable=True), values=dict(BlendMode=0, UVSet01=1), maps=[('green_hikari', 2), ('TextureMap01', 1)]),
        dict(name='grass01_com', shader='FieldGroundShader01', switches={}, values={}, maps=[('GrassTex01', 1)])])
    before_j, _ = _read_glb(path)
    assert gf2glb.recut_cards(path, m, d) == 2
    j, _ = _read_glb(path)
    names = {}
    for mat in j['materials']:
        names[mat['name'].split('|')[0]] = mat
    picture = lambda mat: j['images'][j['textures'][mat['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]['name']
    assert picture(names['grass_s03']) == 'tuft__tufts' and names['grass_s03']['name'] == 'grass_s03|tuft__tufts'
    assert names['grass_s03']['extras']['lg']['tex'][0] == names['grass_s03']['pbrMetallicRoughness']['baseColorTexture']['index'], 'kind 0 reads its bake as slot 0'
    assert picture(names['grass01_com_001']) == 'ground__flowers__cards'
    prims = j['meshes'][0]['primitives']
    for k in (0, 1):
        assert prims[k]['attributes']['TEXCOORD_0'] == prims[k]['attributes']['TEXCOORD_1'], 'the card reads its tuft by the second coordinates'
    assert prims[2]['attributes'] == before_j['meshes'][0]['primitives'][2]['attributes'], 'the ground primitive is as before'
    assert names['grass01_com'] == before_j['materials'][2], 'the ground material is as before'
    assert [p['attributes']['POSITION'] for p in prims] == [p['attributes']['POSITION'] for p in before_j['meshes'][0]['primitives']]
    again = open(path, 'rb').read()
    assert gf2glb.recut_cards(path, m, d) == 0 and open(path, 'rb').read() == again, 'run twice it changes nothing'


def test_the_row_names_every_map_with_tuft_cards():
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    path = os.path.join(root, 'grass-cards-are-cut-from-their-own-tufts.json')
    assert os.path.exists(path), 'the Setup row of the release is missing'
    row = json.load(open(path, encoding='utf-8'))
    assert row['at'] == '1.1.0'
    # The maps whose files hold a FieldGrassShader04 or 05 material, counted from the shipped 1.0.0 scene files (35); with the Let's Go
    # files at hand the stage's own models are read instead (FIRERED_LETSGO_ROMFS).
    assert sorted(row['areas']) == sorted(TUFT_MAPS)


TUFT_MAPS = [
    'celadon', 'cerulean', 'indigo_plateau', 'lavender', 'pallet', 'pewter', 'route10', 'route11', 'route12', 'route13', 'route14', 'route15',
    'route16', 'route17', 'route18', 'route23', 'route24', 'route25', 'route3', 'route4', 'route6', 'route7', 'route9', 'safari_zone_center',
    'safari_zone_east', 'safari_zone_north', 'safari_zone_west', 'saffron', 'saffron_connection', 'seafoam_islands_1f', 'seafoam_islands_b1f',
    'seafoam_islands_b2f', 'seafoam_islands_b3f', 'ssanne_exterior', 'vermilion']


WIDE_ROCK_FENCE_MAPS = ['cerulean', 'route10', 'route11', 'route14', 'route17', 'route21_north', 'route4', 'route5', 'route8', 'saffron', 'vermilion', 'viridian']


def _wide_rock_row():
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    return json.load(open(os.path.join(root, 'fence-cells-under-a-wide-rock-box-get-their-fence.json'), encoding='utf-8'))


def test_the_wide_rock_fence_row_names_the_maps_the_triangle_rule_reaches():
    row = _wide_rock_row()
    assert row['at'] == '1.2.0'
    assert sorted(row['areas']) == WIDE_ROCK_FENCE_MAPS


def test_the_wide_rock_fence_row_is_what_the_shipped_files_say():
    """With the made files of a shipped 1.0.0 install (FIRERED_SHIPPED_LETSGO = its assets/letsgo): the maps with a fence cell the old box test
    called touched and the triangle test does not (cerulean (6,30), route21_north (3,14) and 14 more cells, ... 11 maps), plus route11, whose
    (66,12) the box test already reached but the 1.1.0 row did not name. A map the rule reaches that the row misses keeps its old files."""
    folder = os.environ.get('FIRERED_SHIPPED_LETSGO')
    if not folder:
        print('skipped: FIRERED_SHIPPED_LETSGO is not set: needs the made files of a 1.0.0 install')
        return
    import fence_row_maps
    found = {m for m, (tri, box) in fence_row_maps.maps_reached(folder).items() if set(tri) - set(box)}
    assert sorted(found | {'route11'}) == sorted(_wide_rock_row()['areas'])


SKY_FENCE_MAPS = ['route5']


def _sky_fence_row():
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    return json.load(open(os.path.join(root, 'fences-and-things-lifted-once-on-firered-ground.json'), encoding='utf-8'))


def test_the_lifted_once_row_names_the_maps_whose_fences_were_lifted_twice():
    row = _sky_fence_row()
    assert row['at'] == '1.2.0'
    assert sorted(row['areas']) == SKY_FENCE_MAPS


def test_the_lifted_once_row_is_what_the_shipped_files_say():
    """With the made files of a shipped 1.0.0 install (FIRERED_SHIPPED_LETSGO = its assets/letsgo): the maps with half or more of their fence
    vertices more than 3 over their own ground (Route 5: 99.9 percent, the double move of thing_lift on FireRed ground). A map the rule reaches
    that the row misses keeps its old files."""
    folder = os.environ.get('FIRERED_SHIPPED_LETSGO')
    if not folder:
        print('skipped: FIRERED_SHIPPED_LETSGO is not set: needs the made files of a 1.0.0 install')
        return
    import fence_high_maps
    assert sorted(fence_high_maps.maps_with_high_fences(folder)) == sorted(_sky_fence_row()['areas'])


def test_a_mask_cards_soil_is_its_mean_colour_not_a_stretch_of_the_picture_read_by_the_mask_coordinates():
    """A blended card reads its mask by the model's second coordinates (inside = one texel, the rim = a strip), so a bake that put the soil PICTURE under
    those coordinates drew the card's inside as one texel of it: a flat pale sheet on the ground. The bake carries the soil's mean colour."""
    d = tempfile.mkdtemp()
    soil = Image.new('RGBA', (8, 8), (200, 160, 90, 255))
    for x in range(4):
        for y in range(8):
            soil.putpixel((x, y), (40, 20, 10, 255))          # a dark half, a light half
    soil.save(os.path.join(d, 'soil.png'))
    mask = Image.new('RGBA', (8, 8), (255, 255, 255, 0))
    mask.putpixel((1, 1), (255, 255, 255, 200))
    mask.save(os.path.join(d, 'rim.png'))
    m = dict(textures=['rim', 'soil'])
    mat = dict(shader='FieldGrassShader02', values=dict(BlendMode=5), maps=[('green_hikari', 0), ('TextureMap01', 1)])
    out = Image.open(os.path.join(d, gf2glb._masked_blend_texture(m, mat, d) + '.png')).convert('RGBA')
    assert out.getpixel((1, 1)) == (120, 90, 50, 200), 'the mean of the soil, under the mask alpha'
    assert out.getpixel((0, 0))[3] == 0


def test_the_inside_of_a_blended_soil_card_is_plain_soil_and_only_the_rim_keeps_the_mask():
    d = tempfile.mkdtemp()
    ramp = Image.new('RGBA', (4, 8), (200, 160, 90, 0))
    for y in range(8):
        for x in range(4):
            ramp.putpixel((x, y), (200, 160, 90, 255 if y >= 6 else 0))      # solid at the picture's bottom (v near 0), clear at its top
    ramp.save(os.path.join(d, 'm.png'))
    uv = {0: (-0.05, 0.01), 1: (-0.05, 0.01), 2: (-0.05, 0.01), 3: (0.0, 0.01), 4: (0.0, 0.98), 5: (0.26, 0.98)}
    inside, rim = gf2glb.split_mask_card([0, 1, 2, 3, 4, 5], lambda v: uv[v], gf2glb.mask_alpha_at(os.path.join(d, 'm.png')))
    assert inside == [0, 1, 2] and rim == [3, 4, 5]
    clear = {0: (0.3, 0.98)}
    assert gf2glb.split_mask_card([0, 0, 0], lambda v: clear[v], gf2glb.mask_alpha_at(os.path.join(d, 'm.png'))) == ([], [0, 0, 0]), 'one point, but a clear one: not inside'
