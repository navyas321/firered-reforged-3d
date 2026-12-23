"""Both games' particle emitters read into one record (moves/FORM.md, "Particle files"), on made-up emitters: nothing here is from
either game."""
import struct

from moves import bd_particles, lg_particles


def block(floats=(), ints=(), bytes_=()):
    b = bytearray(lg_particles.BLOCK)
    for at, v in floats:
        struct.pack_into('<f', b, at, v)
    for at, v in ints:
        struct.pack_into('<i', b, at, v)
    for at, v in bytes_:
        b[at] = v
    return bytes(b)


def test_when_how_many_and_how_long_a_lets_go_emitter_fires():
    e = lg_particles.emitter('made', block(floats=[(0x800, 5.0)], ints=[(0x7f4, 12), (0x7fc, 40), (0x808, 3), (0x8b8, 24), (0x8bc, 50)]))
    assert (e['name'], e['delay'], e['duration'], e['count'], e['every'], e['life'], e['life_random']) == ('made', 12, 40, 5.0, 4, 24, 0.5)


def test_size_speed_and_direction():
    e = lg_particles.emitter('made', block(floats=[(0x9c0, 120.0), (0x9c4, 100.0), (0x9c8, 80.0), (0x9cc, 20.0), (0x9d0, 20.0), (0x9d4, 0.0),
                                                   (0x964, 2.5), (0x968, 0.5), (0x970, 1.0), (0x85c, 10.0), (0x860, 0.0), (0x864, 10.0),
                                                   (0x810, 3.0)], bytes_=[(0x753, 0)]))
    assert e['size'] == [120.0, 100.0, 80.0] and e['size_random'] == [0.2, 0.2, 0.0]
    assert (e['speed'], e['push'], e['direction']) == (2.5, 0.5, [0.0, 1.0, 0.0])
    assert (e['radius'], e['position_random'], e['follows']) == ([10.0, 0.0, 10.0], 3.0, True)


def test_the_tables_over_a_life_are_as_long_as_their_counts_say():
    floats = [(0x3c0 + 4 * i, v) for i, v in enumerate((1.0, 0.5, 0.0, 0.0, 0.2, 0.2, 0.2, 1.0))]
    floats += [(0x440 + 4 * i, v) for i, v in enumerate((0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.25))]
    floats += [(0x600 + 4 * i, v) for i, v in enumerate((0.5, 0.5, 0.5, 0.0))]
    e = lg_particles.emitter('made', block(floats=floats, ints=[(0x60, 2), (0x64, 2), (0x70, 1)]))
    assert e['colour'] == [[0.0, 1.0, 0.5, 0.0], [1.0, 0.2, 0.2, 0.2]]
    assert e['alpha'] == [[0.0, 0.0], [0.25, 1.0]]
    assert e['grow'] == [[0.0, 0.5, 0.5, 0.5]]
    assert 'colour_2' not in e and 'alpha_2' not in e


def constant(v):
    return {'minMaxState': 0, 'scalar': v, 'minScalar': v}


def system(**over):
    t = {'lengthInSec': 1.0, 'looping': False, 'startDelay': constant(0.5), 'moveWithTransform': True,
         'InitialModule': {'startLifetime': {'minMaxState': 3, 'scalar': 0.2, 'minScalar': 0.4}, 'startSpeed': constant(0.6),
                           'startSize': constant(1.2), 'startSizeY': constant(1.0), 'startSizeZ': constant(0.8), 'size3D': True,
                           'startRotation': constant(0.0), 'gravityModifier': constant(0.0)},
         'EmissionModule': {'enabled': True, 'rateOverTime': constant(0.0),
                            'm_Bursts': [{'time': 0.0, 'countCurve': constant(5.0), 'cycleCount': 0, 'repeatInterval': 0.1}]},
         'SizeModule': {'enabled': False}, 'ColorModule': {'enabled': False}, 'CustomDataModule': {'enabled': False},
         'ShapeModule': {'enabled': False}}
    t.update(over)
    return t


def test_a_brilliant_diamond_system_gives_the_same_record_in_its_own_frames():
    e = bd_particles.emitter('made', system())
    assert (e['name'], e['delay'], e['duration'], e['count'], e['every'], e['life'], e['life_random']) == ('made', 15, 30, 5.0, 3, 12, 0.5)
    assert e['size'] == [120.0, 100.0, 80.0] and e['speed'] == 2.0 and e['follows'] is True and 'loop' not in e


def test_gravity_and_a_gradient_are_read_where_the_system_has_them():
    gradient = {'m_NumColorKeys': 2, 'm_NumAlphaKeys': 2, 'key0': {'r': 1.0, 'g': 0.0, 'b': 0.0, 'a': 0.0},
                'key1': {'r': 0.0, 'g': 0.0, 'b': 1.0, 'a': 1.0}, 'ctime0': 0, 'ctime1': 65535, 'atime0': 0, 'atime1': 65535}
    t = system(ColorModule={'enabled': True, 'gradient': {'minMaxState': 1, 'maxGradient': gradient}}, looping=True)
    t['InitialModule']['gravityModifier'] = constant(1.0)
    e = bd_particles.emitter('made', t)
    assert e['colour'] == [[0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0]] and e['alpha'] == [[0.0, 0.0], [1.0, 1.0]]
    assert e['fall'] == [0.0, -1.09, 0.0] and e['loop'] is True


def test_an_emitter_that_fires_as_it_travels_is_kept_and_marked_in_both():
    assert lg_particles.emitter('made', block(bytes_=[(0x7f2, 1)]))['travels'] is True
    assert 'travels' not in lg_particles.emitter('made', block())
    t = system(EmissionModule={'enabled': True, 'rateOverTime': constant(0.0), 'rateOverDistance': constant(5.0), 'm_Bursts': []},
               RotationModule={'enabled': True, 'curve': constant(0.0)})
    e = bd_particles.emitter('made', t)
    assert e['travels'] is True and e['per_unit'] == 0.05 and 'spin' not in e and bd_particles.fires(e)
    assert not bd_particles.fires(bd_particles.emitter('made', system(EmissionModule={'enabled': False, 'rateOverTime': constant(0.0)})))


def test_every_key_an_emitter_can_have_stands_on_the_page():
    import os
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'moves', 'FORM.md'), encoding='utf-8') as f:
        page = f.read()
    full = system(EmissionModule={'enabled': True, 'rateOverTime': constant(3.0), 'rateOverDistance': constant(5.0),
                                  'm_Bursts': [{'time': 0.0, 'countCurve': constant(1.0), 'cycleCount': 1, 'repeatInterval': 0.1}] * 2},
                  RotationModule={'enabled': True, 'curve': constant(1.0)}, looping=True,
                  SizeModule={'enabled': True, 'curve': {'scalar': 1.0, 'maxCurve': {'m_Curve': [{'time': 0.0, 'value': 1.0}]}}},
                  ShapeModule={'enabled': True, 'radius': {'value': 1.0}, 'm_Scale': {'x': 1, 'y': 1, 'z': 1}})
    full['InitialModule'].update(gravityModifier=constant(1.0), startRotation=constant(1.0))
    full['ForceModule'] = {'enabled': True, 'x': constant(1.0), 'y': constant(1.0), 'z': constant(1.0)}
    full['ShapeModule'].update(type=10, arc={'value': 90.0})
    cone = dict(full, ShapeModule=dict(full['ShapeModule'], type=8, m_Rotation={'x': 90.0, 'y': 0.0, 'z': 0.0}))
    keys = set(bd_particles.emitter('made', cone)) | set(bd_particles.emitter('made', full, {'_DestColor': 1.0, '_ColorScale': 2.0})) | set(lg_particles.emitter('made', block(floats=[(0x718, 1.0), (0xb4, 1.0), (0xbc, 1.0), (0xc0, 0.5), (0x728, 1.0), (0x72c, 0.5), (0x3b0, 2.0), (0x840, 1.0)], bytes_=[(0x7f2, 1)], ints=[(0x60, 1), (0x64, 1), (0x68, 1), (0x6c, 1), (0x70, 1)])))
    assert sorted(k for k in keys if '`%s`' % k not in page) == []


def test_lets_gos_random_turn_at_birth():
    assert lg_particles.emitter('made', block(floats=[(0x718, -6.2832)]))['turn_random'] == 6.2832
    assert 'turn_random' not in lg_particles.emitter('made', block())


def test_lets_gos_falling_and_drag():
    e = lg_particles.emitter('made', block(floats=[(0xb0, 0.0), (0xb4, -1.0), (0xb8, 0.0), (0xbc, 0.05), (0xc0, 0.95)]))
    assert e['fall'] == [0.0, -0.05, 0.0] and e['drag'] == 0.95
    still = lg_particles.emitter('made', block(floats=[(0xb4, -1.0), (0xc0, 1.0)]))
    assert 'fall' not in still and 'drag' not in still


def test_lets_gos_turning_over_a_life():
    e = lg_particles.emitter('made', block(floats=[(0x728, 0.0436), (0x72c, 0.98), (0x738, 0.1745)]))
    assert (e['spin'], e['spin_random'], e['spin_drag']) == (0.0436, 0.1745, 0.98)
    assert not {'spin', 'spin_random', 'spin_drag'} & set(lg_particles.emitter('made', block(floats=[(0x72c, 1.0)])))


def test_how_the_picture_is_laid_on_and_how_bright():
    e = lg_particles.emitter('made', block(floats=[(0x3b0, 2.0)], bytes_=[(0x89e, 1)]))
    assert (e['blend'], e['bright']) == ('add', 2.0)
    plain = lg_particles.emitter('made', block(floats=[(0x3b0, 1.0)]))
    assert plain['blend'] == 'over' and 'bright' not in plain


def test_the_shape_particles_are_born_in():
    assert lg_particles.emitter('made', block(bytes_=[(0x838, 3)], floats=[(0x840, 6.2832)]))['shape'] == 'disc'
    part = lg_particles.emitter('made', block(bytes_=[(0x838, 1)], floats=[(0x840, 1.5708)]))
    assert (part['shape'], part['arc']) == ('circle', 1.5708)
    assert 'arc' not in lg_particles.emitter('made', block(floats=[(0x840, 6.2832)]))
    assert lg_particles.emitter('made', block(bytes_=[(0x838, 11)]))['shape'] == 'block'


def test_brilliant_diamonds_falling_shape_and_blend():
    t = system(ForceModule={'enabled': True, 'x': constant(0.0), 'y': constant(9.0), 'z': constant(0.0)},
               ShapeModule={'enabled': True, 'type': 10, 'arc': {'value': 90.0}, 'radius': {'value': 1.0}, 'm_Scale': {'x': 1, 'y': 1, 'z': 1}})
    e = bd_particles.emitter('made', t, {'_DestColor': 1.0, '_ColorScale': 1.5})
    assert e['fall'] == [0.0, 1.0, 0.0] and (e['shape'], e['arc'], e['blend'], e['bright']) == ('circle', 1.5708, 'add', 1.5)
    assert bd_particles.emitter('made', system(), {'_DestColor': 10.0})['blend'] == 'over'


def test_a_brilliant_diamond_cone_gives_its_angle_its_filling_and_how_it_is_turned():
    shape = {'enabled': True, 'type': 8, 'angle': 90.0, 'radiusThickness': 0.25, 'length': 2.0, 'm_Rotation': {'x': -90.0, 'y': 0.0, 'z': 0.0},
             'arc': {'value': 360.0}, 'radius': {'value': 1.0}, 'm_Scale': {'x': 1, 'y': 1, 'z': 1}}
    ring = dict(shape, type=17, donutRadius=0.25)
    e = bd_particles.emitter('made', system(ShapeModule=ring))
    assert (e['shape'], e['tube']) == ('donut', 25.0)
    e = bd_particles.emitter('made', system(ShapeModule=shape))
    assert (e['shape'], e['angle'], e['hollow'], e['length'], e['tilt']) == ('cone', 1.5708, 0.75, 200.0, [-1.5708, 0.0, 0.0])
    e = bd_particles.emitter('made', system(ShapeModule=dict(shape, type=4, m_Rotation={'x': 0.0, 'y': 0.0, 'z': 0.0})))
    assert 'length' not in e and 'tilt' not in e


def ramp(first, last):
    keys = {'m_NumColorKeys': 2, 'm_NumAlphaKeys': 1, 'ctime0': 0, 'ctime1': 65535, 'atime0': 0}
    for i, (r, g, b) in enumerate((first, last)):
        keys['key%d' % i] = {'r': r, 'g': g, 'b': b, 'a': 1.0}
    return {'maxGradient': keys}


def test_brilliant_diamonds_material_says_whether_the_second_colour_is_mixed_in_by_the_picture():
    colours = {'enabled': True, 'color0': ramp((1, 0, 0), (1, 0, 0)), 'color1': ramp((0, 0, 1), (0, 0, 1))}
    made_of = lambda n: bd_particles.emitter('made', system(CustomDataModule=colours), {'_ColorTextureExpression': float(n)})
    assert made_of(2)['mix'] is True and made_of(2)['colour_2']
    assert all('mix' not in made_of(n) and 'colour_2' not in made_of(n) for n in (0, 1, 3))


def test_brilliant_diamonds_picture_is_the_shaders_first_with_the_alpha_the_material_names():
    from PIL import Image
    env = lambda i: {'m_Texture': {'m_FileID': 0, 'm_PathID': i}}
    assert bd_particles.main_texture({'m_SavedProperties': {'m_TexEnvs': [('_Texture1', env(2)), ('_Texture0', env(1))]}})['m_PathID'] == 1
    image = Image.new('RGBA', (1, 1), (10, 20, 30, 40))
    assert bd_particles.picture_of(image, {'_AlphaTexture0Channel': 0.0}) == ('', image)
    suffix, made = bd_particles.picture_of(image, {'_AlphaTexture0Channel': 1.0})
    assert (suffix, made.getpixel((0, 0))) == ('-r', (10, 20, 30, 10))
    suffix, made = bd_particles.picture_of(image, {'_ColorTextureExpression': 0.0})
    assert (suffix, made.getpixel((0, 0))) == ('-w', (255, 255, 255, 40))


def test_a_lets_go_emitter_without_colour_keys_has_the_one_colour_and_alpha_written_beside_them():
    floats = [(0x9a0, 1.0), (0x9a4, 0.5), (0x9a8, 0.25), (0x9ac, 0.75)]
    e = lg_particles.emitter('made', block(floats=floats))
    assert e['colour'] == [[0.0, 1.0, 0.5, 0.25]] and e['alpha'] == [[0.0, 0.75]]
    keyed = floats + [(0x3c0 + 4 * i, v) for i, v in enumerate((0.0, 1.0, 0.0, 0.5))] + [(0x440 + 4 * i, v) for i, v in enumerate((0.2, 0.0, 0.0, 0.0))]
    e = lg_particles.emitter('made', block(floats=keyed, ints=[(0x60, 1), (0x64, 1)]))
    assert e['colour'] == [[0.5, 0.0, 1.0, 0.0]] and e['alpha'] == [[0.0, 0.2]]


def test_a_brilliant_diamond_systems_sheet_and_main_picture_are_found():
    assert bd_particles.emitter('made', system(UVModule={'enabled': True, 'tilesX': 4, 'tilesY': 2}))['sheet'] == [4, 2]
    assert 'sheet' not in bd_particles.emitter('made', system())
    none, flame = {'m_FileID': 0, 'm_PathID': 0}, {'m_FileID': 1, 'm_PathID': 7}
    envs = [['_MaskTex', {'m_Texture': {'m_FileID': 0, 'm_PathID': 3}}], ['_MainTex', {'m_Texture': flame}]]
    assert bd_particles.main_texture({'m_SavedProperties': {'m_TexEnvs': envs}}) == flame
    assert bd_particles.main_texture({'m_SavedProperties': {'m_TexEnvs': [['_MainTex', {'m_Texture': none}]]}}) is None


def test_a_lets_go_emitters_one_second_colour_is_read_where_it_says_something():
    e = lg_particles.emitter('made', block(floats=[(0x9b0, 1.0), (0x9b4, 0.25)]))
    assert e['colour_2'] == [[0.0, 1.0, 0.25, 0.0]]
    assert 'colour_2' not in lg_particles.emitter('made', block(floats=[(0x9b0, 1.0), (0x9b4, 1.0), (0x9b8, 1.0)]))     # white: the usual


def test_a_lets_go_emitter_that_fires_as_it_travels_has_its_spacing_and_no_bursts():
    e = lg_particles.emitter('made', block(bytes_=[(0x7f2, 1)], floats=[(0x800, 3.0), (0x824, 4.0)]))
    assert e['travels'] is True and e['per_unit'] == 0.25 and 'count' not in e and 'every' not in e
    still = lg_particles.emitter('made', block(floats=[(0x800, 3.0), (0x824, 4.0)]))
    assert still['count'] == 3.0 and 'per_unit' not in still


def test_lets_gos_follow_byte_says_all_none_or_the_place():
    # 1 is what nearly every emitter that leaves a trail has: its particles stay where they were born (a reading).
    assert [lg_particles.emitter('made', block(bytes_=[(0x753, n)]))['follows'] for n in (0, 1, 2)] == [True, False, True]


def test_a_distorting_material_draws_no_picture_of_its_own():
    assert bd_particles.emitter('made', system(), {'_Distortion': 1.0})['distorts'] is True
    assert 'distorts' not in bd_particles.emitter('made', system(), {'_Distortion': 0.0})
    assert 'distorts' not in bd_particles.emitter('made', system())
    assert bd_particles.emitter('made', system(), {'_Distortion': 1.0, '_DistortionStrengthX': 0.2, '_DistortionStrengthY': 0.1})['bend'] == [0.2, 0.1]


def test_a_mesh_particles_mesh_is_held_in_our_space():
    mesh = bd_particles.mesh_of([(1.0, 2.0, 3.0), (0.0, 0.0, 0.0), (0.5, 0.0, 0.0)], [(0.0, 0.25), (1.0, 0.0), (0.5, 1.0)], [(0, 1, 2)])
    assert mesh == {'pos': [[-1.0, 2.0, 3.0], [0.0, 0.0, 0.0], [-0.5, 0.0, 0.0]],          # mirrored across x, as the models are
                    'uv': [[0.0, 0.75], [1.0, 1.0], [0.5, 0.0]], 'tris': [0, 2, 1]}      # up from the top; wound the other way


def test_lets_gos_emitter_that_moves_keeps_its_keys():
    keys = struct.pack('<III', 1, 2, 0) + struct.pack('<8f', 400.0, 400.0, 0.0, 0.0, 0.0, 0.0, 0.0, 24.0)
    assert lg_particles.path_of(keys) == [[0.0, 400.0, 400.0, 0.0], [24.0, 0.0, 0.0, 0.0]]
    assert lg_particles.path_of(keys[:20]) == []


def test_a_materials_further_pictures_multiply_the_first_tiled_as_they_are_scaled():
    from PIL import Image
    first = Image.new('RGBA', (4, 1), (200, 100, 50, 255))
    second = Image.new('RGBA', (2, 1), (255, 255, 255, 255))
    second.putpixel((1, 0), (0, 255, 0, 51))
    made = bd_particles.combined(first, [(second, (2.0, 1.0))])
    assert [made.getpixel((x, 0)) for x in range(4)] == [(200, 100, 50, 255), (0, 100, 0, 51)] * 2
    floats = {'_ColorTexture1BlendType': 0.0, '_ColorTexture2BlendType': 1.0}
    assert bd_particles.multiplied(floats) == ['_Texture1']          # an added layer is not read
    assert bd_particles.multiplied({}) == []


def primitive_file(points, uvs, indices):
    """A made-up FRES of one model of one mesh, holding only what the reader asks: its vertex list, its mesh, its buffers."""
    base, rlt = 0x400, 0x300
    b = bytearray(base)
    b[:8] = b'FRES    '
    struct.pack_into('<I', b, 0x18, rlt)
    struct.pack_into('<Q', b, 0x28, 0x40)                                       # the models
    b[0x40:0x44] = b'FMDL'
    struct.pack_into('<Q', b, 0x40 + 0x30, 0x100)                               # its shapes
    b[0x100:0x104] = b'FSHP'
    struct.pack_into('<QQ', b, 0x100 + 0x18, 0x140, 0x200)                      # vertex list, mesh
    b[0x140:0x144] = b'FVTX'
    struct.pack_into('<Q', b, 0x140 + 0x10, 0x1a0)                              # attributes
    struct.pack_into('<QQ', b, 0x140 + 0x38, 0x1d0, 0x1e0)                      # buffer sizes, strides
    struct.pack_into('<IBBHI', b, 0x140 + 0x50, 8, 2, 1, 0, len(points))        # the buffer's place, past the indices
    for k, (name, form, at) in enumerate(((b'_p0', 0x0518, 0), (b'_u0', 0x0512, 12))):
        text = 0x280 + 8 * k
        struct.pack_into('<H', b, text, len(name))
        b[text + 2:text + 2 + len(name)] = name
        struct.pack_into('<Q', b, 0x1a0 + 16 * k, text)
        struct.pack_into('>H', b, 0x1a0 + 16 * k + 8, form)
        struct.pack_into('<HH', b, 0x1a0 + 16 * k + 12, at, 0)
    struct.pack_into('<I', b, 0x1d0, 16 * len(points))
    struct.pack_into('<I', b, 0x1e0, 16)
    struct.pack_into('<IIII', b, 0x200 + 0x20, 0, 3, 1, len(indices))           # face buffer, triangles, two bytes, how many
    struct.pack_into('<QIIII', b, rlt + 0x10 + 24, 0, base, 0, 0, 0)            # the second section: the buffers
    faces = struct.pack('<%dH' % len(indices), *indices).ljust(8, b'\0')
    verts = b''.join(struct.pack('<3f2e', *p, *u) for p, u in zip(points, uvs))
    return bytes(b) + faces + verts


def test_an_emitters_primitive_is_read_and_flattened_as_its_size_says():
    data = primitive_file([(100.0, 0.0, 0.0), (0.0, 100.0, 50.0), (0.0, 0.0, 0.0)], [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)], [0, 1, 2])
    mesh, = lg_particles.primitives(data)
    assert mesh == {'pos': [[100.0, 0.0, 0.0], [0.0, 100.0, 50.0], [0.0, 0.0, 0.0]], 'uv': [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
                    'tris': [0, 1, 2]}
    assert lg_particles.flattened(mesh, [2.0, 2.0, 0.2])['pos'][1] == [0.0, 100.0, 5.0]
    assert lg_particles.primitives(b'FRES    ' + bytes(20)) == []


def vfxb(parent, child):
    """A made-up particle file of one set with one emitter that has one child emitter, holding only what the reader asks."""
    none, head = 0xffffffff, 0x20
    first, second = 0x100, 0x100 + head + lg_particles.BLOCK
    whole = second + head + lg_particles.BLOCK
    b = bytearray(0x40 + whole)
    b[:4] = b'VFXB'

    def section(at, tag, size, kid):
        b[at:at + 4] = tag
        struct.pack_into('<IIIIIIH', b, at + 4, size, kid, none, none, head, 0, 0)

    section(0x40, b'ESET', whole, first)
    for at, size, kid, name, block_ in ((0x40 + first, whole - first, second - first, b'trailing', parent), (0x40 + second, whole - second, none, b'trail', child)):
        section(at, b'EMTR', size, kid)
        b[at + head:at + head + lg_particles.BLOCK] = block_
        b[at + head + 0x10:at + head + 0x10 + len(name)] = name
    return bytes(b)


def test_a_lets_go_child_emitter_says_whose_it_is_when_it_starts_and_what_it_takes_over():
    parent, child = block(ints=[(0x8b8, 20)]), block(ints=[(0x7f8, 60), (0x808, 4)], bytes_=[(0x7da, 1), (0x7de, 1)])
    one, two = lg_particles.read(vfxb(parent, child))
    assert (one['name'], two['name']) == ('trailing', 'trail') and 'born_of' not in one
    # it goes on as long as its parent's particle lives
    assert two['born_of'] == {'emitter': 0, 'at': 0.6, 'inherit': ['rotation', 'colour']} and (two['every'], two['duration']) == (5, 20)
    plain = lg_particles.read(vfxb(parent, block(ints=[(0x7f8, 100)])))[1]
    assert plain['born_of'] == {'emitter': 0, 'at': 1.0, 'inherit': []}
