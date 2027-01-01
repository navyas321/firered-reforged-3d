"""Both games' particle emitters read into one record (moves/FORM.md, "Particle files"), on made-up emitters: nothing here is from
either game."""
import math
import os
import struct

import pytest

from moves import bd_particles, lg_particles, lg_program
import game_files
import lg_particle


def block(floats=(), ints=(), bytes_=()):
    b = bytearray(lg_particles.BLOCK)
    b[0x898] = 1                                # blending on, as most of the game's emitters have it
    b[0x750] = 1                                # drawn, as all but 34 are
    b[0x8b0] = b[0x8b1] = b[0x8b2] = 1          # every axis turns, as the made-up turns of these tests say
    for at, v in floats:
        struct.pack_into('<f', b, at, v)
    for at, v in ints:
        struct.pack_into('<i', b, at, v)
    for at, v in bytes_:
        b[at] = v
    return bytes(b)


# Each picture's slide switch and size switch on (0xa51 and 0xa53 + 0x10 k): what a block holds of times and slide is read.
SWITCHED_ON = [(at + 0x10 * k, 1) for k in range(3) for at in (0xa51, 0xa53)]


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


def test_the_spread_of_a_speed_along_its_direction_is_read():
    way = [(0x968, 0.5), (0x970, 1.0)]
    assert lg_particles.emitter('made', block(floats=way + [(0x978, 70.0)]))['spread'] == 70.0
    assert 'spread' not in lg_particles.emitter('made', block(floats=way))
    assert 'spread' not in lg_particles.emitter('made', block(floats=[(0x970, 1.0), (0x978, 70.0)])), 'no speed along it: nothing to throw'


def test_the_tables_over_a_life_are_as_long_as_their_counts_say():
    floats = [(0x3c0 + 4 * i, v) for i, v in enumerate((1.0, 0.5, 0.0, 0.0, 0.2, 0.2, 0.2, 1.0))]
    floats += [(0x440 + 4 * i, v) for i, v in enumerate((0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.25))]
    floats += [(0x600 + 4 * i, v) for i, v in enumerate((0.5, 0.5, 0.5, 0.0))]
    e = lg_particles.emitter('made', block(floats=floats, ints=[(0x60, 2), (0x64, 2), (0x70, 1)], bytes_=[(0x99e, 2)]))
    assert e['colour'] == [[0.0, 1.0, 0.5, 0.0], [1.0, 0.2, 0.2, 0.2]]
    assert e['alpha'] == [[0.0, 0.0], [0.25, 1.0]]
    assert e['grow'] == [[0.0, 0.5, 0.5, 0.5]]
    assert 'colour_2' not in e and 'alpha_2' not in e


def test_an_alpha_the_block_says_is_one_value_is_that_value_whatever_its_table_holds():
    # HYDRO PUMP's hit star: one value 0.65 at 0x9ac, and a table of one key that says 1
    floats = [(0x9ac, 0.65), (0x440, 1.0), (0x44c, 0.0)]
    one = lg_particles.emitter('made', block(floats=floats, ints=[(0x64, 1)]))
    assert [[t, round(v, 2)] for t, v in one['alpha']] == [[0.0, 0.65]]
    assert lg_particles.emitter('made', block(floats=floats, ints=[(0x64, 1)], bytes_=[(0x99e, 2)]))['alpha'] == [[0.0, 1.0]], 'the table, where it says so'
    assert lg_particles.emitter('made', block(floats=[(0x440, 1.0)], ints=[(0x64, 1)]))['alpha'] == [[0.0, 1.0]], 'no one value: as read'


def test_a_cut_emitter_whose_one_alpha_is_nothing_keeps_it_the_shape_being_its_pictures():
    # HYPER BEAM's `tubu`: alpha expression 2 (the cut sum), one value 0, a table of one key that says 1
    said = [(0x8f9, 2)]
    cut = lg_particles.emitter('made', block(floats=[(0x440, 1.0)], ints=[(0x64, 1)], bytes_=said))
    assert cut['alpha'] == [[0.0, 0.0]]
    assert lg_particles.emitter('made', block(floats=[(0x440, 1.0)], ints=[(0x64, 1)]))['alpha'] == [[0.0, 1.0]], 'no cut: as read'


def constant(v):
    return {'minMaxState': 0, 'scalar': v, 'minScalar': v}


def system(**over):
    t = {'lengthInSec': 1.0, 'looping': False, 'startDelay': constant(0.5), # (Unity's simulation space: 0 local, so the particles go with their system)
         'moveWithTransform': 0,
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


def test_a_start_size_between_two_curves_is_read():
    """BUG-5e1a7bea (RAPID SPIN's ribbons all 60): each particle's size is between the two curves, by when it is born; which
    curve is the higher is read from its values, not its name."""
    def curve(*keys):
        return {'m_Curve': [{'time': t, 'value': v} for t, v in keys]}
    high = curve((0.0, 0.001), (0.07, 0.002), (0.2, 0.006), (0.3, 0.01))
    low = curve((0.0, 0.001), (0.07, 0.001), (0.2, 0.004), (0.3, 0.006))
    for first, second in ((high, low), (low, high)):
        t = system()
        t['InitialModule'].update(startSize={'minMaxState': 2, 'scalar': 100.0, 'maxCurve': first, 'minCurve': second}, size3D=False)
        e = bd_particles.emitter('made', t)
        assert e['size'] == [100.0, 100.0, 100.0] and e['size_random'] == [0.0, 0.0, 0.0]
        assert [list(k) for k in e['size_birth']] == [[0.0, 0.1], [0.07, 0.2], [0.2, 0.6], [0.3, 1.0]]
        assert [list(k) for k in e['size_birth_low']] == [[0.0, 0.1], [0.07, 0.1], [0.2, 0.4], [0.3, 0.6]]
        assert 'start size curve' not in e.get('unread', [])


def test_a_mesh_that_cuts_the_faces_turned_from_the_eye_says_so():
    """BUG-5e1a7bea: `_Cull` 2 draws the near faces alone (RAPID SPIN's far half was drawn twice)."""
    def of(cull):
        return bd_particles.emitter('made', system(), material={'_Cull': cull}, renderer={'m_RenderMode': 4})
    assert of(2.0).get('near') is True and 'inside' not in of(2.0)
    assert of(1.0).get('inside') is True and 'near' not in of(1.0)
    assert 'near' not in of(0.0)
    assert 'near' not in bd_particles.emitter('made', system(), material={'_Cull': 2.0}, renderer={'m_RenderMode': 0})


def test_a_fixed_gradient_steps_and_does_not_glide():
    """BUG-5e1a7c4e (GIGA IMPACT's clouds at half their cover): a gradient of mode 1 holds each key's value back to the key
    before it, colour and alpha alike."""
    white, red = {'r': 1.0, 'g': 1.0, 'b': 1.0, 'a': 0.0}, {'r': 1.0, 'g': 0.0, 'b': 0.0, 'a': 1.0}
    gradient = {'m_Mode': 1, 'm_NumColorKeys': 2, 'm_NumAlphaKeys': 2, 'key0': white, 'key1': red,
                'ctime0': int(0.2 * 65535), 'ctime1': 65535, 'atime0': int(0.2 * 65535), 'atime1': 65535}

    def at(keys, when):
        if when <= keys[0][0]:
            return keys[0][1:]
        for a, b in zip(keys, keys[1:]):
            if a[0] <= when <= b[0] and b[0] > a[0]:
                k = (when - a[0]) / (b[0] - a[0])
                return [x + (y - x) * k for x, y in zip(a[1:], b[1:])]
        return keys[-1][1:]

    colour, alpha = bd_particles._keys(gradient)
    assert at(alpha, 0.1) == [0.0] and at(alpha, 0.6) == [1.0]
    assert at(colour, 0.1) == [1.0, 1.0, 1.0] and at(colour, 0.6) == [1.0, 0.0, 0.0]
    colour, alpha = bd_particles._keys(dict(gradient, m_Mode=0))
    assert abs(at(alpha, 0.6)[0] - 0.5) < 0.01 and abs(at(colour, 0.6)[1] - 0.5) < 0.01


def test_a_fixed_gradient_keeps_its_step_through_the_start_colour():
    """BUG-5e1a7c4e (D-2348 rule 3): the product of the start colour and the colour over life kept one key a moment, so GIGA
    IMPACT's balls still faded in from 0.2 to the end of their life."""
    white = {'r': 1.0, 'g': 1.0, 'b': 1.0}
    gradient = {'m_Mode': 1, 'm_NumColorKeys': 1, 'm_NumAlphaKeys': 2, 'key0': dict(white, a=0.0), 'key1': dict(white, a=1.0),
                'ctime0': 0, 'ctime1': 65535, 'atime0': int(0.2 * 65535), 'atime1': 65535}
    alpha = bd_particles._keys(gradient)[1]
    for product in (bd_particles._times(bd_particles.WHITE[1], alpha), bd_particles._times(alpha, bd_particles.WHITE[1])):
        assert [bd_particles._at(product, t) for t in (0.19, 0.21, 0.6)] == [[0.0], [1.0], [1.0]], product
    assert bd_particles._times([[0.0, 0.5], [1.0, 1.0]], [[0.0, 1.0]]) == [[0.0, 0.5], [1.0, 1.0]], 'no step, one key a moment'


def test_local_space_goes_with_its_system():
    assert bd_particles.emitter('made', system(moveWithTransform=0))['follows'] is True
    assert bd_particles.emitter('made', system(moveWithTransform=1))['follows'] is False
    custom = bd_particles.emitter('made', system(moveWithTransform=2))
    assert custom['follows'] is False and 'simulation space' in custom['unread']


def test_a_shapes_own_place_is_read():
    # FLAME WHEEL: every system's shape stands 0.15 m up.
    shape = {'enabled': True, 'radius': {'value': 0.4}, 'm_Scale': {'x': 1, 'y': 1, 'z': 1}, 'm_Position': {'x': 0.0, 'y': 0.15, 'z': 0.0}}
    assert bd_particles.emitter('made', system(ShapeModule=shape))['path'] == [[0, 0.0, 15.0, 0.0]]
    shape['m_Position'] = {'x': 0.0, 'y': 0.0, 'z': 0.0}
    assert 'path' not in bd_particles.emitter('made', system(ShapeModule=shape))


def test_a_mesh_stood_up_about_z_alone_says_its_whole_turn():
    # FLAME WHEEL's glow: a flat disc stood up about z, which was laid flat on its side.
    t = system()
    t['InitialModule'].update(rotation3D=True, startRotationX=constant(0.0), startRotationY=constant(0.0), startRotation=constant(-1.5708))
    e = bd_particles.emitter('made', t, renderer={'m_RenderMode': 4})
    assert e['draw'] == 'mesh' and e['turn3'] == [[0.0, 0.0], [0.0, 0.0], [-1.5708, 0.0]]
    t['InitialModule']['startRotation'] = constant(0.0)
    assert 'turn3' not in bd_particles.emitter('made', t, renderer={'m_RenderMode': 4})


def test_a_turn_over_life_about_x_is_read():
    # FLAME WHEEL's band rolls about its axle: each particle its own speed between the two.
    fast = {'minMaxState': 3, 'scalar': 3.491, 'minScalar': 2.618}
    t = system(RotationModule={'enabled': True, 'separateAxes': True, 'curve': constant(0.0), 'x': fast, 'y': constant(0.0)})
    assert bd_particles.emitter('made', t)['spin_across'] == [[0.1018, 0.0291], [0.0, 0.0]]
    t['RotationModule']['separateAxes'] = False
    assert 'spin_across' not in bd_particles.emitter('made', t)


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
                  ShapeModule={'enabled': True, 'radius': {'value': 1.0}, 'm_Scale': {'x': 1, 'y': 1, 'z': 1}, 'randomPositionAmount': 1.0})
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


def test_what_the_program_itself_does_with_the_alpha_and_the_fall():
    """The programs' own lines: the picture program kills a texel whose alpha is at most the block's figure at 0x5e8; a vertex program
    that loads the gravity (0xb0) works the fall out itself, over the frames as a whole, not frame by frame."""
    fragment = 'LDC.F32X4 R0.z, buf6[1504];\nSLE.F32 R0.y, R0.x, R0.z;\nKIL NE.x;'
    vertex = 'LDC.F32X4 R1.xyz, buf6[176];'
    said = lg_particles.program_says({'fall': [0.0, -1.0, 0.0]}, block(floats=[(0x5e8, 0.5)]), vertex, fragment)
    assert said == {'alpha_test': 0.5, 'fall_whole': True}
    assert lg_particles.program_says({}, block(), vertex, fragment) == {}
    assert lg_particles.program_says({'fall': [0.0, -1.0, 0.0]}, block(floats=[(0x5e8, 0.5)]), None, 'MOV.F R0, R1;') == {}


def test_lets_gos_turning_over_a_life():
    e = lg_particles.emitter('made', block(floats=[(0x728, 0.0436), (0x72c, 0.98), (0x738, 0.1745)]))
    assert (e['spin'], e['spin_random'], e['spin_drag']) == (0.0436, 0.349, 0.98)      # either way by 0.1745: the whole width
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


def test_lets_gos_arc_stands_as_its_blocks_byte_says_about_the_angle_it_names():
    def of(arc, angle, starts=0, random=0, shape=1):
        return lg_particles.emitter('made', block(bytes_=[(0x838, shape), (0x839, random), (0x83a, starts)], floats=[(0x840, arc), (0x848, angle)]))
    # Byte 0x83a is 0: the angle is the arc's middle. The dash dust: 90 degrees at 180, square behind the runner.
    assert of(1.5708, 3.1416)['arc_from'] == 2.3562
    assert of(1.5708, 0.0)['arc_from'] == -0.7854
    # FIRE BLAST's arms: 130 degrees at 220 are 155 to 285.
    arms = of(2.2689, 3.8397)
    assert abs(arms['arc_from'] - 2.7053) < 2e-4
    # Byte 0x83a is 1: the angle is where the arc starts. SURF's wave, 90 at 315; BILL's smoke, 90 at 0, is unchanged.
    assert of(1.5708, 5.4978, starts=1)['arc_from'] == 5.4978
    assert 'arc_from' not in of(1.5708, 0.0, starts=1)
    assert 'arc_from' not in of(3.1416, 1.5708)
    assert 'arc_from' not in of(6.2832, 0.0)
    assert 'arc_from' not in of(4.7124, 0.0, random=1)


def scattered(amount, scale):
    shape = {'enabled': True, 'type': 0, 'radius': {'value': 0.0001}, 'm_Scale': dict(zip('xyz', scale)), 'randomPositionAmount': amount}
    return bd_particles.emitter('made', system(ShapeModule=shape))


def test_brilliant_diamonds_random_position_is_scaled_by_its_shape():
    # RAPID SPIN's `up_wind`: Unity multiplies the amount by the shape's Scale, so 5 under 0.01 is 5 units (5 cm), not 500.
    e = scattered(5.0, (0.01, 0.01, 0.01))
    assert e['scatter'] == [5.0, 5.0, 5.0] and 'position_random' not in e


def test_a_flat_shapes_random_position_stays_in_its_plane():
    assert scattered(10.0, (0.01, 0.0, 0.01))['scatter'] == [10.0, 0.0, 10.0]


def test_a_random_position_under_a_scale_of_one_is_the_amount():
    assert scattered(0.1, (1, 1, 1))['scatter'] == [10.0, 10.0, 10.0]


def test_no_random_position_writes_no_scatter():
    e = scattered(0.0, (0.01, 0.01, 0.01))
    assert 'scatter' not in e and 'position_random' not in e


def shaped(type_, **more):
    shape = {'enabled': True, 'type': type_, 'radius': {'value': 1.0}, 'm_Scale': {'x': 1, 'y': 1, 'z': 1}}
    shape.update(more)
    return bd_particles.emitter('made', system(ShapeModule=shape))


def test_a_spheres_thickness_says_how_much_of_it_bears():
    assert shaped(0, radiusThickness=1.0)['shape'] == 'ball'
    e = shaped(0, radiusThickness=0.0)
    assert e['shape'] == 'sphere' and 'hollow' not in e
    e = shaped(0, radiusThickness=0.25)
    assert (e['shape'], e['hollow']) == ('sphere', 0.75)
    e = shaped(10, radiusThickness=0.25)
    assert (e['shape'], e['hollow']) == ('disc', 0.75)


def test_a_rectangles_size_is_its_scale():
    e = shaped(18, m_Scale={'x': 2.0, 'y': 1.2, 'z': 0.0})
    assert (e['shape'], e['radius']) == ('block', [100.0, 60.0, 0.0])


def test_an_edge_bears_along_y_and_a_box_along_z_each_turned_as_it_is():
    turn = {'x': -90.0, 'y': 0.0, 'z': 0.0}
    for type_, word in ((12, 'line_y'), (5, 'block_z'), (15, 'block_z')):
        e = shaped(type_, m_Rotation=turn)
        assert (e['shape'], e['tilt']) == (word, [-1.5708, 0.0, 0.0])


def test_the_two_shares_of_a_particles_way_are_read():
    e = shaped(0, sphericalDirectionAmount=0.5, randomDirectionAmount=0.25)
    assert (e['way_out'], e['way_random']) == (0.5, 0.25)
    e = shaped(0, sphericalDirectionAmount=0.0)
    assert 'way_out' not in e and 'way_random' not in e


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
    assert all('mix' not in made_of(n) and 'colour_2' not in made_of(n) for n in (0, 1))
    # 3 adds the second colour to the first times the picture (the design of 12-23): it is kept, and is no mix
    assert 'mix' not in made_of(3) and made_of(3)['colour_2']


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
    e = lg_particles.emitter('made', block(floats=keyed, ints=[(0x60, 1), (0x64, 1)], bytes_=[(0x99e, 2)]))
    assert e['colour'] == [[0.5, 0.0, 1.0, 0.0]] and e['alpha'] == [[0.0, 0.2]]


def test_a_brilliant_diamond_systems_sheet_and_main_picture_are_found():
    assert bd_particles.emitter('made', system(UVModule={'enabled': True, 'tilesX': 4, 'tilesY': 2}))['sheet'] == [4, 2]
    assert 'sheet' not in bd_particles.emitter('made', system())
    none, flame = {'m_FileID': 0, 'm_PathID': 0}, {'m_FileID': 1, 'm_PathID': 7}
    envs = [['_MaskTex', {'m_Texture': {'m_FileID': 0, 'm_PathID': 3}}], ['_MainTex', {'m_Texture': flame}]]
    assert bd_particles.main_texture({'m_SavedProperties': {'m_TexEnvs': envs}}) == flame
    assert bd_particles.main_texture({'m_SavedProperties': {'m_TexEnvs': [['_MainTex', {'m_Texture': none}]]}}) is None


def test_a_lets_go_emitters_one_second_colour_is_read_where_it_says_something(monkeypatch):
    monkeypatch.setattr(lg_particles, 'ON', frozenset())      # (the word 'colour' drops it: its own test)
    e = lg_particles.emitter('made', block(floats=[(0x9b0, 1.0), (0x9b4, 0.25)]))
    assert e['colour_2'] == [[0.0, 1.0, 0.25, 0.0]]
    assert 'colour_2' not in lg_particles.emitter('made', block(floats=[(0x9b0, 1.0), (0x9b4, 1.0), (0x9b8, 1.0)]))     # white: the usual


def test_a_lets_go_emitter_that_fires_as_it_travels_says_the_least_and_the_most_way_of_a_frame():
    """BUG-5e1a7be6, D-2332: TAKE DOWN's hoops, one each 3 units with at most 5 units of way counted a frame."""
    e = lg_particles.emitter('made', block(bytes_=[(0x7f2, 1)], floats=[(0x824, 3.0), (0x828, 1.0), (0x82c, 5.0)]))
    assert e['way'] == [1.0, 5.0]
    assert 'way' not in lg_particles.emitter('made', block(bytes_=[(0x7f2, 1)], floats=[(0x824, 3.0)]))
    assert 'way' not in lg_particles.emitter('made', block(floats=[(0x828, 1.0), (0x82c, 5.0)]))


def test_a_lets_go_emitter_that_fires_as_it_travels_has_its_spacing_and_no_bursts():
    e = lg_particles.emitter('made', block(bytes_=[(0x7f2, 1)], floats=[(0x800, 3.0), (0x824, 4.0)]))
    assert e['travels'] is True and e['per_unit'] == 0.25 and 'count' not in e and 'every' not in e
    still = lg_particles.emitter('made', block(floats=[(0x800, 3.0), (0x824, 4.0)]))
    assert still['count'] == 3.0 and 'per_unit' not in still


def test_a_lets_go_trail_fired_by_the_way_not_marked_once_goes_on_along_the_whole_way():
    """BUG-c6de142b (WILL-O-WISP's flame trails): an emitter that fires as it travels holds no count, so `goes_on` passed it
    over and its trail ended with its first 6 frames, before the fire had left the user."""
    def of(once):
        trail = block(bytes_=[(0x7f2, 1), (lg_particles.ONCE, once)], floats=[(0x800, 1.0), (0x824, 30.0)], ints=[(0x7fc, 6), (0x808, 2)])
        return lg_particles.read(vfxb(trail, block()), goes_on=True)[0]
    assert of(0).get('loop') is True and of(0)['per_unit'] == round(1 / 30, 6) and 'count' not in of(0)
    assert 'loop' not in of(1) and of(1)['duration'] == 6


def test_a_move_s_part_that_never_dies_is_read_so():
    """BUG-5e1a7c38: WATERFALL's rock and water hold 1 at 0x8a8 and went at their life of 100 in a set that runs 135 frames."""
    def of(endless, once=1):
        part = block(bytes_=[(lg_particles.ENDLESS, endless), (lg_particles.ONCE, once)], floats=[(0x800, 1.0)], ints=[(0x8b8, 100)])
        return lg_particles.read(vfxb(part, block()), goes_on=True)[0]
    assert of(1)['endless'] is True and of(1)['life'] == 100 and 'endless' not in of(0)
    # (born once: one that fires again and never dies would pile up)
    assert of(1, once=0)['endless'] is True and 'loop' not in of(1, once=0) and of(0, once=0)['loop'] is True


def test_waterfall_s_rock_and_water_never_die_in_let_s_go_s_file():
    path = os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'particle', 'ew127', 'ew127_waterfall.ptcl')
    if not os.path.isfile(path):
        pytest.skip('no Let\'s Go files here')
    with open(path, 'rb') as f:
        got = {e['name']: e.get('endless') for e in lg_particles.read(f.read(), goes_on=True)}
    assert got == {'wall': True, 'base_Color': True, 'shibuki': True, 'highlight': True, 'tubu': None}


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
    # which layers count is the material's mode (`_MultiTextureMode`, the shader's own names): a picture left in a material of fewer
    # pictures is not drawn; how a counted one joins is its blend (`combined`, below).
    assert bd_particles.multiplied({'_MultiTextureMode': 2.0}) == ['_Texture1']
    assert bd_particles.multiplied({}) == []


def primitive_file(points, uvs, indices, uv=(0x0512, '2e'), alphas=None, second=None):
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
    struct.pack_into('<IBBHI', b, 0x140 + 0x50, 8, 3 if alphas else 2, 1, 0, len(points))        # the buffer's place, past the indices
    held = ((b'_p0', 0x0518, 0), (b'_u0', uv[0], 12)) + (((b'_c0', 0x010b, 20),) if alphas else ()) + (((b'_u1', uv[0], 16),) if second else ())
    if second:
        struct.pack_into('<IBBHI', b, 0x140 + 0x50, 8, 3, 1, 0, len(points))
    for k, (name, form, at) in enumerate(held):
        text = 0x280 + 8 * k
        struct.pack_into('<H', b, text, len(name))
        b[text + 2:text + 2 + len(name)] = name
        struct.pack_into('<Q', b, 0x1a0 + 16 * k, text)
        struct.pack_into('>H', b, 0x1a0 + 16 * k + 8, form)
        struct.pack_into('<HH', b, 0x1a0 + 16 * k + 12, at, 0)
    struct.pack_into('<I', b, 0x1d0, (24 if alphas else 16) * len(points))
    struct.pack_into('<I', b, 0x1e0, 24 if alphas else 16)
    struct.pack_into('<IIII', b, 0x200 + 0x20, 0, 3, 1, len(indices))           # face buffer, triangles, two bytes, how many
    struct.pack_into('<QIIII', b, rlt + 0x10 + 24, 0, base, 0, 0, 0)            # the second section: the buffers
    faces = struct.pack('<%dH' % len(indices), *indices).ljust(8, b'\0')
    if second:
        struct.pack_into('<I', b, 0x1d0, 24 * len(points))
        struct.pack_into('<I', b, 0x1e0, 24)
        return bytes(b) + faces + b''.join((struct.pack('<3f' + uv[1], *p, *u) + struct.pack('<' + uv[1], *w)).ljust(24, b'\0') for p, u, w in zip(points, uvs, second))
    verts = b''.join(struct.pack('<3f' + uv[1], *p, *u).ljust(20, b'\0') + bytes((255, 0, 0, a)) if alphas
                     else struct.pack('<3f' + uv[1], *p, *u).ljust(16, b'\0') for p, u, a in zip(points, uvs, alphas or uvs))
    return bytes(b) + faces + verts


def test_an_emitters_primitive_is_read_with_the_depth_its_file_gives():
    data = primitive_file([(100.0, 0.0, 0.0), (0.0, 100.0, 50.0), (0.0, 0.0, 0.0)], [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)], [0, 1, 2])
    mesh, = lg_particles.primitives(data)
    assert mesh == {'pos': [[100.0, 0.0, 0.0], [0.0, 100.0, 50.0], [0.0, 0.0, 0.0]], 'uv': [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
                    'tris': [0, 1, 2]}
    assert lg_particles.primitives(b'FRES    ' + bytes(20)) == []


def test_a_meshs_second_picture_places_are_kept():
    at = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 0.0)]
    mesh, = lg_particles.primitives(primitive_file(at, [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)], [0, 1, 2], second=[(0.5, 0.5), (0.25, 1.0), (1.0, 0.25)]))
    assert mesh['uv'] == [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]] and mesh['uv2'] == [[0.5, 0.5], [0.25, 1.0], [1.0, 0.25]]


def test_a_program_says_which_pictures_are_read_at_the_second_places():
    """The mesh's two places come in one input, the second in z and w. Here the picture of slot 1 is read at them, slot 0 at the
    first (CONFUSION's ball)."""
    vertex = '''!!NVvp5.0
MOV.F R1.xy, vertex.attrib[1];
MOV.F R4.xy, vertex.attrib[1].zwzw;
MOV.F result.attrib[2].xy, R1;
MOV.F result.attrib[2].zw, R4.xyxy;
END
'''
    pixel = '''!!NVfp5.0
LDC.U64 D1.x, buf14[8];
LDC.U64 D0.x, buf14[0];
TEX.F R1.xyz, fragment.attrib[2].zwzw, handle(D1.x), 2D;
TEX.F R0.xyz, fragment.attrib[2], handle(D0.x), 2D;
END
'''
    assert lg_program.second_slots(vertex, pixel) == [1]
    assert lg_program.second_slots(vertex.replace('.zwzw', ''), pixel) == []


def test_a_value_written_over_inside_an_if_that_holds_the_whole_program_is_let_go():
    """BUG-5e1a7c59 (WRAP's swirls, thin lines for broad sickles): a register that carried the second places is written again with
    the first inside two IFs that close at the program's end. Such an IF is no branch; one with work after it still is."""
    body = 'MOV.F R4.xy, vertex.attrib[1].zwzw;\nMOV.F R1.xy, R4;\nMOV.F R4.xy, vertex.attrib[1];\nMOV.F result.attrib[2].xy, R4;\n'
    pixel = 'LDC.U64 D1.x, buf14[8];\nTEX.F R1.xyz, fragment.attrib[2], handle(D1.x), 2D;\nEND\n'
    whole = '!!NVvp5.0\nIF NE.x;\nIF NE.y;\n' + body + 'ENDIF;\nENDIF;\nEND\n'
    assert lg_program.second_slots(whole, pixel) == []
    partly = '!!NVvp5.0\nMOV.F R4.xy, vertex.attrib[1].zwzw;\nIF NE.x;\nMOV.F R4.xy, vertex.attrib[1];\nENDIF;\nMOV.F result.attrib[2].xy, R4;\nEND\n'
    assert lg_program.second_slots(partly, pixel) == [1]


def test_a_mesh_keeps_its_second_places_only_where_the_emitters_program_reads_them():
    mesh = {'pos': [], 'uv': [], 'uv2': [[0.5, 0.5]], 'tris': []}
    pair = ('MOV.F R4.xy, vertex.attrib[1].zwzw;\nMOV.F result.attrib[2].xy, R4;',
            'LDC.U64 D1.x, buf14[8];\nTEX.F R1.xyz, fragment.attrib[2], handle(D1.x), 2D;')
    block = bytearray(lg_particles.BLOCK)
    one = {'mesh': mesh}
    lg_particles.at_second_places(one, block, [pair])
    assert one['second_places'] == [1] and one['mesh']['uv2'] == [[0.5, 0.5]]
    other = {'mesh': mesh}
    lg_particles.at_second_places(other, block, [(pair[0].replace('.zwzw', ''), pair[1])])
    assert 'second_places' not in other and 'uv2' not in other['mesh'] and 'uv2' in mesh


def test_a_meshs_own_colour_is_kept_where_the_emitters_program_multiplies_by_it():
    """HYPER BEAM's beam and HYDRO PUMP's jet are coloured point by point, and their programs multiply the picture by it."""
    at = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 0.0)]
    mesh, = lg_particles.primitives(primitive_file(at, [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)], [0, 1, 2], alphas=[255, 255, 255]))
    assert mesh['colour'] == [[1.0, 0.0, 0.0]] * 3 and 'alpha' not in mesh
    pair = ('MOV.F result.attrib[4], vertex.attrib[3];', 'OUTPUT result_color0 = result.color;\nMUL.F32 result_color0.xyz, R1, fragment.attrib[4];')
    block = bytearray(lg_particles.BLOCK)
    one = {'mesh': mesh}
    lg_particles.own_colour(one, block, [pair])
    assert one['mesh']['colour'] == mesh['colour']
    other = {'mesh': mesh}
    lg_particles.own_colour(other, block, [(pair[0], 'MUL.F32 result_color0.xyz, R1, fragment.attrib[0];')])
    assert 'colour' not in other['mesh'] and 'colour' in mesh


def test_a_meshs_picture_places_held_as_whole_numbers_are_read():
    # Tail Whip's, Sand Attack's, String Shot's and Confusion's meshes hold them as shares of a whole number. Not read, every point
    # took the picture's corner: the whole mesh wore one dot of its picture.
    points = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 0.0)]
    for form, stored, full in ((0x0109, '2B', 255), (0x0209, '2b', 127), (0x0112, '2H', 65535), (0x0212, '2h', 32767)):
        data = primitive_file(points, [(0, 0), (full, 0), (0, full)], [0, 1, 2], uv=(form, stored))
        mesh, = lg_particles.primitives(data)
        assert mesh['uv'] == [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], hex(form)


def test_a_meshs_own_alpha_by_point_is_read():
    # HYPER BEAM's beam fades to nothing at its end on the target: the rim past it holds no alpha. Not read, the rim was drawn
    # whole and the beam ended in cut corners beside its burst.
    points = [(1.0, 0.0, -13.0), (0.0, 1.0, -5.0), (0.0, 0.0, 5.0)]
    uvs = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]
    mesh, = lg_particles.primitives(primitive_file(points, uvs, [0, 1, 2], alphas=(0, 51, 255)))
    assert mesh['alpha'] == [0.0, 0.2, 1.0]
    whole, = lg_particles.primitives(primitive_file(points, uvs, [0, 1, 2], alphas=(255, 255, 255)))
    assert 'alpha' not in whole


def one_colour(r, g, b, a=1.0):
    return {'r': r, 'g': g, 'b': b, 'a': a}


def white_gradient():
    return {'m_NumColorKeys': 1, 'm_NumAlphaKeys': 1, 'key0': one_colour(1.0, 1.0, 1.0), 'ctime0': 0, 'atime0': 0}


def custom(**over):
    return dict({'enabled': True, 'color1': {'minMaxState': 0, 'maxColor': one_colour(1.0, 0.42, 0.0), 'maxGradient': white_gradient()}}, **over)


def test_a_colour_record_is_read_by_its_state():
    e = bd_particles.emitter('made', system(CustomDataModule=custom()), {'_ColorTextureExpression': 2.0})
    assert e['colour_2'] == [[0.0, 1.0, 0.42, 0.0]] and e['alpha_2'] == [[0.0, 1.0]] and e['mix'] is True
    two = {'minMaxState': 2, 'maxColor': one_colour(1.0, 0.0, 0.0), 'minColor': one_colour(0.0, 0.0, 1.0, 0.5)}
    e = bd_particles.emitter('made', system(CustomDataModule=custom(color1=two)), {'_ColorTextureExpression': 2.0})
    assert e['colour_2_low'] == [[0.0, 0.0, 0.0, 1.0]] and e['alpha_2_low'] == [[0.0, 0.5]]
    e = bd_particles.emitter('made', system(CustomDataModule=custom(color1={'minMaxState': 9})))
    assert 'colour_2' not in e and 'colour state' in e['unread']


def test_the_start_colour_and_the_colour_over_life_are_the_tint():
    t = system(CustomDataModule=custom(color0={'minMaxState': 0, 'maxColor': one_colour(0.5, 0.5, 0.5)}),
               ColorModule={'enabled': True, 'gradient': {'minMaxState': 1, 'maxGradient': white_gradient()}})
    t['InitialModule']['startColor'] = {'minMaxState': 0, 'maxColor': one_colour(1.0, 1.0, 1.0, 0.639)}
    e = bd_particles.emitter('made', t)
    assert e['tint_alpha'] == [[0.0, 0.639]] and e['tint'] == [[0.0, 1.0, 1.0, 1.0]] and e['colour'] == [[0.0, 0.5, 0.5, 0.5]]
    assert 'tint' not in bd_particles.emitter('made', system(CustomDataModule=custom()))


def test_the_renderer_says_how_a_particle_is_drawn():
    stretched = {'m_RenderMode': 1, 'm_LengthScale': 1.0, 'm_VelocityScale': 0.021, 'm_Pivot': {'x': 0.0, 'y': 0.25, 'z': 0.0}}
    e = bd_particles.emitter('made', system(), renderer=stretched)
    assert e['draw'] == 'stretched' and e['stretch'] == [1.0, 0.63] and e['pivot'] == [0.0, 0.25, 0.0]
    assert bd_particles.emitter('made', system(), renderer={'m_RenderMode': 5})['draw'] == 'none'
    assert 'render mode' in bd_particles.emitter('made', system(), renderer={'m_RenderMode': 7})['unread']
    assert 'draw' not in bd_particles.emitter('made', system(), renderer={'m_RenderMode': 0})


def test_a_stretched_particles_sheet_is_counted_along_its_length():
    t = system(UVModule={'enabled': True, 'tilesX': 1, 'tilesY': 8})
    e = bd_particles.emitter('made', t, renderer={'m_RenderMode': 1})
    assert e['sheet'] == [8, 1] and e['quarter'] is True and 'reversed' not in e      # no curve: it plays as cut (BUG-5e1a7bce, test_bd_hammer.py)
    e = bd_particles.emitter('made', t)
    assert e['sheet'] == [1, 8] and 'quarter' not in e
    assert bd_particles.emitter('made', t, renderer={'m_RenderMode': 1}, picture=(1024, 128))['sheet'] == [8, 1]
    square = bd_particles.emitter('made', t, renderer={'m_RenderMode': 1}, picture=(128, 1024))
    assert square['sheet'] == [1, 8] and 'quarter' not in square
    # square neither way: a stretched particle's grid is not settled; any other's is as said (the next test)
    assert 'sheet grid' in bd_particles.emitter('made', t, renderer={'m_RenderMode': 1}, picture=(512, 512))['unread']


def test_the_material_says_how_the_two_colours_and_the_picture_combine():
    for expression, word, second in ((0, 'colour', False), (1, 'picture', False), (2, 'mix', True), (3, 'add', True)):
        e = bd_particles.emitter('made', system(CustomDataModule=custom()), {'_ColorTextureExpression': float(expression)})
        assert (e['combine'], 'colour_2' in e) == (word, second)
    assert 'combine' in bd_particles.emitter('made', system(), {'_ColorTextureExpression': 4.0})['unread']
    assert 'blend pair' in bd_particles.emitter('made', system(), {'_SrcColor': 2.0, '_DestColor': 6.0})['unread']  # a pair no word names: (3, 10) is read since the shader's pass states it


def test_a_mesh_particles_whole_start_turn_and_the_velocity_module_are_read():
    spread = {'minMaxState': 3, 'scalar': 3.1416, 'minScalar': -3.1416}
    t = system(VelocityModule={'enabled': True, 'x': constant(0.0), 'y': constant(0.6), 'z': constant(0.0), 'orbitalX': constant(5.0)})
    t['InitialModule'].update(rotation3D=True, startRotationX=spread, startRotationY=constant(0.0), startRotation=constant(1.5708))
    e = bd_particles.emitter('made', t, renderer={'m_RenderMode': 4})
    assert e['turn3'] == [[-3.1416, 2.0], [0.0, 0.0], [1.5708, 0.0]]
    assert e['orbit'] == [0.1667, 0.0, 0.0] and e['velocity'] == [0.0, 2.0, 0.0]


def test_a_blend_is_read_from_its_pair_and_its_op():
    def of(source, destination, op=0):
        return bd_particles.emitter('made', system(), {'_SrcColor': float(source), '_DestColor': float(destination), '_BlendOpColor': float(op)})
    for pair, word in (((5, 1), 'add'), ((5, 10), 'over'), ((5, 1, 2), 'subtract'), ((0, 3), 'multiply'), ((4, 1), 'screen')):
        e = of(*pair)
        assert (e['blend'], 'unread' in e, 'solid' in e, 'premultiplied' in e) == (word, False, False, False), pair
    assert (of(1, 0)['blend'], of(1, 0)['solid']) == ('over', True)
    assert (of(1, 10)['blend'], of(1, 10)['premultiplied']) == ('over', True)
    assert (of(1, 1)['blend'], of(1, 1)['solid']) == ('add', True)
    # the particle shader's pass takes its blend from these three numbers: two pairs more, said by name
    for pair, word in (((3, 10), 'squared'), ((5, 10, 2), 'reverse')):
        e = of(*pair)
        assert (e['blend'], 'unread' in e) == (word, False), pair
    assert 'blend pair' in of(2, 6)['unread'] and 'blend pair' in of(5, 0)['unread']      # asks an alpha test too


def test_a_grid_that_is_not_stretched_is_as_said_whatever_its_cells_shape():
    t = system(UVModule={'enabled': True, 'tilesX': 8, 'tilesY': 1})
    e = bd_particles.emitter('made', t, picture=(512, 256))
    assert e['sheet'] == [8, 1] and 'unread' not in e and 'quarter' not in e


def test_the_frame_over_time_is_read_as_its_curve_and_the_start_frame_as_a_range():
    def of(**more):
        return bd_particles.emitter('made', system(UVModule=dict({'enabled': True, 'tilesX': 8, 'tilesY': 1}, **more)))
    def curve(*keys):
        return {'minMaxState': 1, 'scalar': 1.0, 'maxCurve': {'m_Curve': [{'time': t, 'value': v} for t, v in keys]}}
    assert of(frameOverTime=curve((0.0, 1.0), (1.0, 0.0)))['frames_at'] == [[0.0, 1.0], [1.0, 0.0]]
    assert 'frames_at' not in of(frameOverTime=curve((0.0, 0.0), (1.0, 1.0)))
    e = of(frameOverTime=curve((0.0, 0.0), (1.0, 1.0)), startFrame={'minMaxState': 3, 'scalar': 0.5, 'minScalar': 0.0})
    assert e['first_random'] == [0.0, 0.5]
    assert of(frameOverTime=curve((0.0, 0.0), (1.0, 1.0)), timeMode=2, fps=15.0)['fps'] == 15.0
    assert 'sheet time' in of(frameOverTime=curve((0.0, 0.0), (1.0, 1.0)), timeMode=1)['unread']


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
    assert two['born_of'] == {'emitter': 0, 'at': 0.6, 'inherit': ['rotation']} and (two['every'], two['duration']) == (5, 20)
    plain = lg_particles.read(vfxb(parent, block(ints=[(0x7f8, 100)])))[1]
    assert plain['born_of'] == {'emitter': 0, 'at': 1.0, 'inherit': []}


def test_a_lets_go_child_that_takes_its_parents_size_is_that_large(monkeypatch):
    """The byte at 0x7d9 (between the velocity's and the turn's): the child is as large as its parent's particle, times the rate at
    0x7ec, and grows with it from there; its own size is not read (CONFUSION's ring at the hit, one unit across of its own, is the
    ball's; LEECH SEED's glint, a hundred of its own, is its grain's)."""
    parent = block(floats=[(0x9c0, 40.0), (0x9c4, 30.0), (0x9c8, 40.0)], ints=[(0x8b8, 20)])
    takes = lambda own: block(floats=[(0x9c0, own), (0x9c4, own), (0x9c8, own), (0x7ec, 0.5)], ints=[(0x7f8, 60)], bytes_=[(0x7d9, 1)])
    for own in (1.0, 100.0):
        two = lg_particles.read(vfxb(parent, takes(own)))[1]
        assert two['size'] == [20.0, 15.0, 20.0] and two['born_of']['inherit'] == ['size'], own
    without = block(floats=[(0x9c0, 1.0), (0x9c4, 1.0), (0x9c8, 1.0), (0x7ec, 0.5)], ints=[(0x7f8, 60)])
    two = lg_particles.read(vfxb(parent, without))[1]
    assert two['size'] == [1.0, 1.0, 1.0] and two['born_of']['inherit'] == []
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'child_size'})
    two = lg_particles.read(vfxb(parent, takes(100.0)))[1]
    assert two['size'] == [100.0, 100.0, 100.0] and two['born_of']['inherit'] == []


def test_a_sub_emitters_child_says_whose_particles_it_is_born_of():
    def sub(to, kind=0, flags=0):
        return {'emitter': {'m_FileID': 0, 'm_PathID': to}, 'type': kind, 'properties': flags, 'emitProbability': 1.0}
    def read(*subs, extra=()):
        parent = system(SubModule={'enabled': True, 'subEmitters': list(subs)})
        all_ = [(1, parent), (2, system()), *extra]
        return bd_particles.children([(i, t, bd_particles.emitter(str(i), t)) for i, t in all_])
    one, two = read(sub(2, 0, 5))
    assert 'unread' not in one and two['born_of'] == {'emitter': 0, 'at': 0.0, 'inherit': ['colour', 'rotation']}
    assert read(sub(2, 2, 2))[1]['born_of'] == {'emitter': 0, 'at': 1.0, 'inherit': ['size']}
    # born at a collision and one system borne by two are not played: the parent says so
    for held in (read(sub(2, 1)), read(sub(2), sub(2, 2))):
        assert held[0]['unread'] == ['sub-emitter'] and 'born_of' not in held[1]
    holds = lambda to: system(SubModule={'enabled': True, 'subEmitters': [sub(to)]})
    chain = lambda *trees: bd_particles.children([(i, t, bd_particles.emitter(str(i), t)) for i, t in enumerate(trees, 1)])
    # a child of a child is read (CHARM's hearts, born of their carriers, bear their own stars and dots)
    out = chain(holds(2), holds(3), system())
    assert not any('unread' in e for e in out) and out[1]['born_of']['emitter'] == 0 and out[2]['born_of']['emitter'] == 1
    # a third generation is not played: the parent that would bear it says so
    out = chain(holds(2), holds(3), holds(4), system())
    assert out[2]['unread'] == ['sub-emitter'] and 'born_of' not in out[3]


def test_an_empty_sub_emitter_slot_is_no_child():
    """A slot left empty names no system (m_PathID 0): nothing is borne of it, and two systems with such a slot share no child."""
    def holds(*to):
        return system(SubModule={'enabled': True, 'subEmitters': [{'emitter': {'m_FileID': 0, 'm_PathID': n}, 'type': 0, 'properties': 6, 'emitProbability': 1.0} for n in to]})
    out = bd_particles.children([(i, t, bd_particles.emitter(str(i), t)) for i, t in ((1, holds(0)), (2, holds(0)), (3, holds(0, 4)), (4, system()))])
    assert [e.get('unread') for e in out] == [None, None, None, None]
    assert out[3]['born_of'] == {'emitter': 2, 'at': 0.0, 'inherit': ['size', 'rotation']}


def test_a_trail_is_read_with_its_life_width_and_colours():
    def of(**over):
        trail = dict({'enabled': True, 'mode': 0, 'ratio': 1.0, 'lifetime': constant(0.5), 'widthOverTrail': constant(2.0), 'worldSpace': True,
                      'dieWithParticles': False, 'inheritParticleColor': True,
                      'colorOverTrail': {'minMaxState': 1, 'maxGradient': white_gradient()}}, **over)
        return bd_particles.emitter('made', system(TrailModule=trail))
    e = of()
    assert e['trail'] == {'life': 0.5, 'width': 2.0, 'colour': [[0.0, 1.0, 1.0, 1.0]], 'alpha': [[0.0, 1.0]], 'world': True, 'dies': False, 'inherit': True}
    assert 'trail' not in e.get('unread', ())
    assert 'trail' in of(mode=1)['unread'] and 'trail' in of(lifetime={'minMaxState': 1, 'scalar': 1.0})['unread']


def test_a_stretched_grid_square_neither_way_takes_the_pictures_grid_from_the_not_stretched():
    said = {}
    t = system(UVModule={'enabled': True, 'tilesX': 8, 'tilesY': 1})
    bd_particles.grid_said(said, 'p', t, {'m_RenderMode': 1})
    assert said == {}                                   # a stretched particle's says nothing of the picture
    bd_particles.grid_said(said, 'p', t, {'m_RenderMode': 0})
    assert said == {('p', 8): {(8, 1)}}
    def settled(grids):
        e = bd_particles.emitter('made', system(UVModule={'enabled': True, 'tilesX': 1, 'tilesY': 8}), renderer={'m_RenderMode': 1}, picture=(512, 512))
        assert 'sheet grid' in e['unread'] and e['sheet'] == [1, 8]
        e.update(picture={'across': 1, 'down': 8}, grid_of=['p', 1, 8])
        bd_particles.settle({'a.ptcl': [e]}, grids)
        assert 'grid_of' not in e
        return e['picture'], 'unread' in e
    assert settled(said) == ({'across': 8, 'down': 1, 'quarter': True}, False)
    assert settled({('p', 8): {(1, 8)}}) == ({'across': 1, 'down': 8}, False)
    for grids in ({('p', 8): {(8, 1), (1, 8)}}, {('p', 8): {(4, 2)}}):
        assert settled(grids) == ({'across': 1, 'down': 8}, False), grids      # nothing settles it: its own counts
    # Said by no other: a strip one cell wide runs along the particle's length (the pictures of the twenty such show their cells side by
    # side), so it is turned as any other stretched one is.
    assert settled({}) == ({'across': 8, 'down': 1, 'quarter': True}, False)

def test_a_stretched_sheet_nothing_else_settles_is_cut_by_its_own_columns_and_rows():
    """AURA SPHERE's lightning (12 by 1: twelve bolts side by side), GIGA IMPACT's shards (4 by 1: four side by side) and ICICLE
    CRASH's smoke (1 by 4, said another way elsewhere) are square neither way: each is cut as the file says and held no longer."""
    for (across, down), size, said in (((12, 1), (1024, 128), {}), ((4, 1), (128, 128), {}), ((1, 4), (512, 512), {('p', 4): {(2, 2)}})):
        e = bd_particles.emitter('made', system(UVModule={'enabled': True, 'tilesX': across, 'tilesY': down}), renderer={'m_RenderMode': 1}, picture=size)
        assert 'sheet grid' in e['unread'] and e['sheet'] == [across, down]
        e.update(picture={'across': across, 'down': down}, grid_of=['p', across, down])
        bd_particles.settle({'a.ptcl': [e]}, said)
        assert 'sheet grid' not in e.get('unread', ()) and e['picture'] == {'across': across, 'down': down}, (across, down)


def with_part(data, tag, body):
    """`vfxb`'s file with one plugin part on its first emitter."""
    none, head, emitter, held = 0xffffffff, 0x20, 0x40 + 0x100, bytearray(data)
    part = bytearray(head) + body
    part[:4] = tag
    struct.pack_into('<IIIIIIH', part, 4, len(part), none, none, none, head, 0, 0)
    struct.pack_into('<I', held, emitter + 0x10, len(held) - emitter)
    for at in (0x40, emitter):                          # the set and the emitter hold it
        struct.pack_into('<I', held, at + 4, struct.unpack_from('<I', held, at + 4)[0] + len(part))
    return bytes(held) + bytes(part)


def test_a_statuss_spin_field_takes_its_particles_round_the_upright_axis():
    import math
    plain = vfxb(block(ints=[(0x8b8, 40)]), block(ints=[(0x7f8, 100)]))
    body = bytearray(308)
    struct.pack_into('<fIf', body, 0, 0.0262, 1, 0.0)      # the confused Pokemon's chicks: radians a frame, the axis (y)
    held = with_part(plain, b'FSPN', body)
    turn = lg_particles.read(held, spins=True)[0]['orbit']
    assert turn[0] == 0 and turn[2] == 0
    # A chick at frame 60 stands a quarter of the way round the ring from where it stood at frame 0.
    assert abs(math.degrees(turn[1] * 60) - 90) < 0.5, turn
    # The field's third number is a speed outward a frame (BUG-5e1a7c81, design/aurora-strands-design-1231.md).
    assert 'orbit_out' not in lg_particles.read(held, spins=True)[0]
    struct.pack_into('<fIf', body, 0, 0.08727, 2, 0.1)
    assert lg_particles.read(with_part(plain, b'FSPN', body), spins=True)[0]['orbit_out'] == 0.1
    # A move's own spin field is not read yet: its made file stays as it was.
    assert 'orbit' not in lg_particles.read(held)[0]


def test_a_moves_emitter_not_marked_to_fire_once_fires_until_its_step_ends():
    """TRI ATTACK's three balls fired one burst of eight frames and were gone for the rest of the ninety they are held."""
    held = block(floats=[(0x800, 1.0)], ints=[(0x7fc, 2), (0x808, 7), (0x8b8, 8)])
    once = block(floats=[(0x800, 1.0)], ints=[(0x7fc, 2), (0x808, 7), (0x8b8, 8)], bytes_=[(0x7f0, 1)])
    e = lg_particles.read(vfxb(held, block()), goes_on=True)[0]
    assert (e['loop'], e['every'], e['duration']) == (True, 8, 8)
    assert 'loop' not in lg_particles.read(vfxb(once, block()), goes_on=True)[0]
    assert 'loop' not in lg_particles.read(vfxb(held, block()))[0]


def test_the_dish_that_takes_light_away_under_jump_kicks_foot_lies_on_the_ground():
    """ew026's `hit_ring_back`: a dish of 125 units, 75 deep, turned -30 degrees about x by its emitter. Its axis points up."""
    import math
    held = block(floats=[(0x788, -0.5236), (0x714, 0.5236), (0x718, 6.2832)], bytes_=[(0x8aa, 3)])
    mesh = {'pos': [[0.0, 0.0, 0.0], [97.4, 0.0, 62.0], [62.5, -108.2, 75.0]]}
    def made(blend):
        return lg_particles.lies_level(lg_particles.own_turn({'blend': blend, 'mesh': mesh}, held), held)
    (a, wide), _, _ = made('subtract')['turn3']
    up = (0.0, -math.sin(a), math.cos(a))     # where the dish's own z points after the turn about x
    assert wide == 0 and up[1] > math.cos(math.radians(5)), up
    assert made('over')['turn3'] == lg_particles.own_turn({'blend': 'over', 'mesh': mesh}, held)['turn3']


def test_a_lets_go_trail_part_is_a_trail_as_long_as_it_says():
    plain = vfxb(block(ints=[(0x8b8, 40)]), block(ints=[(0x7f8, 100)]))
    assert 'trail' not in lg_particles.read(plain)[0]
    for tag, size, at, frames, share in ((b'EP02', 44, 0x14, 10, 0.25), (b'EP03', 132, 0x18, 100, 1.0)):
        body = bytearray(size)
        # A float: how every trail part of the game's files holds it (it was written here as a whole number, which the reader took).
        struct.pack_into('<f', body, at, frames)
        made = lg_particles.read(with_part(plain, tag, body))[0]
        assert made['trail_part'] == tag.decode()
        # (this made-up part's first word is 0: an EP03 stripe of word 0 also says its picture lies across, the file's own program)
        lies = {'lay': 'across'} if tag == b'EP03' else {}
        assert made['trail'] == {'life': share, 'width': 1.0, 'colour': [[0.0, 1.0, 1.0, 1.0]], 'alpha': [[0.0, 1.0]],
                                 'world': True, 'dies': True, 'inherit': True, **lies}, tag


def test_a_layer_is_taken_only_when_the_mode_counts_it():
    """The shader's `_MultiTextureMode`: Tex1 (0, 1) one picture, Tex2 (2 to 5) two, Tex3 (6 to 13) three."""
    of = lambda mode: bd_particles.multiplied({'_MultiTextureMode': float(mode), '_ColorTexture1BlendType': 0.0, '_ColorTexture2BlendType': 0.0})
    assert [of(0), of(1), of(2), of(5), of(6), of(13)] == [[], [], ['_Texture1'], ['_Texture1'], ['_Texture1', '_Texture2'], ['_Texture1', '_Texture2']]


def test_a_colour_channel_one_keeps_the_alpha_and_gives_a_white_picture():
    """`_ColorTexture<k>Channel`: Rgb, One, OneMinusRgb, Alpha, OneMinusAlpha; `_AlphaTexture<k>Channel`: Alpha, R, One, OneMinusAlpha, OneMinusR."""
    from PIL import Image
    image = Image.new('RGBA', (1, 1), (10, 20, 30, 40))
    of = lambda colour, alpha: bd_particles.picture_of(image, {'_ColorTexture0Channel': float(colour), '_AlphaTexture0Channel': float(alpha)})[1].getpixel((0, 0))
    assert of(1, 0) == (255, 255, 255, 40)
    assert [of(2, 0), of(3, 0), of(4, 0)] == [(245, 235, 225, 40), (40, 40, 40, 40), (215, 215, 215, 40)]
    assert [of(0, 2), of(0, 3), of(0, 4)] == [(10, 20, 30, 255), (10, 20, 30, 215), (10, 20, 30, 245)]
    # each way has a name of its own, so two materials of one picture keep two files
    names = {bd_particles.picture_of(image, {'_ColorTexture0Channel': float(c), '_AlphaTexture0Channel': float(a)})[0] for c in range(5) for a in range(5)}
    assert len(names) == 25


def test_a_layer_joins_by_its_own_colour_and_alpha_blends():
    """`_ColorTexture<k>BlendType` and `_AlphaTexture<k>BlendType`: Mul, Plus, Minus (the shader's names), each its own."""
    from PIL import Image
    first = Image.new('RGBA', (1, 1), (100, 50, 200, 100))
    layer = Image.new('RGBA', (1, 1), (60, 60, 60, 60))
    of = lambda colour, alpha: bd_particles.combined(first, [(layer, (1.0, 1.0), colour, alpha)]).getpixel((0, 0))
    assert of(1, 0) == (160, 110, 255, 23)
    assert of(2, 1) == (40, 0, 140, 160)
    assert of(0, 2) == (23, 11, 47, 40)


def test_a_keyword_without_a_row_holds_its_move():
    """The material carries the names of what its numbers ask as keywords; one the reader has no row for is not guessed."""
    e = bd_particles.emitter('made', system(), {'_keywords': {'_COMBINER_ICE01', '_ALPHAEXPRESSION_COMBOAMULA0'}})
    assert e['unread'] == ['combiner ice01']
    assert bd_particles.emitter('made', system(), {'_keywords': {'_STRIPEENABLED_ON'}})['unread'] == ['keyword stripeenabled_on']
    known = {'_STRIPEENABLED_OFF', '_SOFTPARTICLESENABLED_ON', '_MULTITEXTUREMODE_TEX2_00', '_COLORTEXTURE1BLENDTYPE_PLUS', '_DISTORTION_OFF',
             '_SPHEREMAPENABLED_TEX1_OFF', '_COMBINERANIM0', '_ALPHATEST_GREATEREQUAL', '_MULCOLORENABLED_ON'}
    assert 'unread' not in bd_particles.emitter('made', system(), {'_keywords': known})


def test_a_dissolve_keeps_its_first_picture_whole():
    """A combiner keyword: the further pictures are not multiplied in, the emitter says which combiner it is and holds its move. The
    dissolve's stand-in: the first picture times the first colour, the second colour left out."""
    colours = {'enabled': True, 'color0': ramp((1, 0, 0), (1, 0, 0)), 'color1': ramp((0, 0, 1), (0, 0, 1))}
    floats = {'_ColorTextureExpression': 2.0, '_MultiTextureMode': 6.0, '_keywords': {'_COMBINER_DISSOLVE_TEX01_COL_MULTI', '_COMBINERANIM0'}}
    assert bd_particles.multiplied(floats) == []
    e = bd_particles.emitter('made', system(CustomDataModule=colours), floats)
    assert e['combiner'] == 'dissolve_tex01_col_multi' and 'combiner dissolve_tex01_col_multi' in e['unread']
    assert e['combine'] == 'picture' and 'colour_2' not in e and 'mix' not in e


def test_a_dissolve_with_keys_wears_its_picture_away_and_keeps_the_second_colour_its_material_uses(monkeypatch):
    """The dissolve's stand-in once the material says its keys: the picture wears away (`alpha_erode`), more as the second key falls,
    the fade the first colour had multiplies what is left, a second colour the material uses (`_ColorTextureExpression` 2) draws the dark
    parts, and the move is no longer held. A material that says the first colour alone (1) keeps the first alone: mixing its unused
    second in turned a flame brown."""
    from moves import lg_particles
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'dissolve'})     # the stand-in, where the sum is not drawn
    colours = {'enabled': True, 'color0': ramp((1, 0, 0), (1, 0, 0)), 'color1': ramp((0, 0, 1), (0, 0, 1))}
    words = {'_ColorTextureExpression': 2.0, '_keywords': {'_COMBINER_DISSOLVE_TEX01_COL_MULTI', '_COMBINERANIM0'}}
    keys = [(0.9, 2.0, 1.0, 0.0), (0.88, 1.5, 1.0, 0.5), (0.85, 0.5, 1.0, 1.0), (0.85, 0.5, 1.0, 1.0)]
    e = bd_particles.emitter('made', system(CustomDataModule=colours), {**words, '_dissolve_keys': keys})
    assert e['alpha_erode'] == 1 and e['alpha'] == [[0.0, 0.0], [0.5, 0.25], [1.0, 0.75]] and 'alpha_low' not in e
    assert e['alpha_2'] == [[0.0, 1.0]], "the first colour's own fade"
    assert e['combine'] == 'mix' and e['mix'] is True and e['colour_2'] == [[0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 1.0]]
    assert 'unread' not in e
    alone = bd_particles.emitter('made', system(CustomDataModule=colours), {**words, '_ColorTextureExpression': 1.0, '_dissolve_keys': keys})
    assert alone['alpha_erode'] == 1 and 'colour_2' not in alone and 'mix' not in alone and alone['combine'] == 'picture'
    # keys whose second number does not fall: it wears by our own curve
    still = bd_particles.emitter('made', system(CustomDataModule=colours), {**words, '_dissolve_keys': [(0.95, 0.8, 1.0, 0.0)] * 2})
    assert still['alpha'] == bd_particles.WEAR and still['alpha_erode'] == 1 and 'unread' not in still
    # without keys it is held as before, and a material without the keyword is left alone
    bare = bd_particles.emitter('made', system(CustomDataModule=colours), words)
    assert bare['unread'] == ['combiner dissolve_tex01_col_multi'] and 'alpha_erode' not in bare
    plain = bd_particles.emitter('made', system(CustomDataModule=colours), {'_ColorTextureExpression': 1.0, '_dissolve_keys': keys})
    assert 'alpha_erode' not in plain and 'colour_2' not in plain and 'unread' not in plain


def test_the_alpha_expression_says_whether_the_second_alpha_joins():
    """`_AlphaExpression`: ComboAMulA0 (0), ComboAMulA0MulA1 (1), and the three others."""
    colours = {'enabled': True, 'color0': ramp((1, 0, 0), (1, 0, 0)), 'color1': ramp((0, 0, 1), (0, 0, 1))}
    of = lambda n, expression=2: bd_particles.emitter('made', system(CustomDataModule=colours),
                                                      {'_AlphaExpression': float(n), '_ColorTextureExpression': float(expression)})
    assert 'alpha_gain' not in of(0) and 'unread' not in of(0)
    assert of(1)['alpha_gain'] is True and 'unread' not in of(1)
    assert of(1, expression=1)['alpha_2'] and 'colour_2' not in of(1, expression=1), 'its alpha stays where its colour is not used'
    # (2, ComboAMinusOneMinusA0MulTwo, is drawn since the player cuts it per texel; 3 and 4 were held until the player
    # learned to wear a picture away (`alpha_erode`): they are read now, and only a number past the shader's five is held)
    assert all('unread' not in of(n) and of(n)['alpha_erode'] in (1, 4) for n in (3, 4))
    assert of(5)['unread'] == ['alpha expression'] and bd_particles.holds('alpha expression')


def test_a_particle_that_lives_for_ever_is_read():
    """Unity's endless start lifetime: its normalised age stays at the start, so it is a life far past any move."""
    t = system()
    t['InitialModule']['startLifetime'] = {'minMaxState': 0, 'scalar': float('inf'), 'minScalar': float('inf')}
    e = bd_particles.emitter('made', t)
    assert e['life'] >= 100000 and e['life_random'] == 0


def test_a_picture_of_sixteen_bits_a_channel_is_read():
    """Unity's RGBA64: each channel's high byte, its rows from the bottom; the library's own way to it fails."""
    class Held:
        m_TextureFormat, m_Width, m_Height = 74, 1, 2

        def get_image_data(self):
            return bytes((0, 10, 0, 20, 0, 30, 0, 40)) + bytes((0, 50, 0, 60, 0, 70, 0, 80)) + bytes(2)      # the smaller sizes follow

        @property
        def image(self):
            raise ValueError('unknown raw mode for given image mode')

    image = bd_particles.picture_held(Held())
    assert [image.getpixel((0, y)) for y in (0, 1)] == [(50, 60, 70, 80), (10, 20, 30, 40)]


def test_the_cut_alpha_expression_is_said_for_the_player():
    """`_AlphaExpression` 2, ComboAMinusOneMinusA0MulTwo: twice what the picture's alpha and the particle's together have over 1 (the names
    read as the shader's other expressions do: Mul before Minus)."""
    e = bd_particles.emitter('made', system(), {'_AlphaExpression': 2.0})
    assert e['alpha_cut'] is True and 'unread' not in e and 'alpha_gain' not in e


def test_the_eroding_alpha_expressions_are_said_for_the_player():
    """`_AlphaExpression` 3, ComboAMinusA0MulA1, and 4, ClampComboAMinusA0MulFourMulA1: the first colour's alpha A0 is taken off the
    pictures' (in the game's emitters it grows from 0 to 1 over a particle's life: they wear away), then A1, the second colour's alpha,
    multiplies; 4 multiplies what is left by four first. The second colour's alpha stays, which the other expressions drop."""
    for said, times in ((3.0, 1), (4.0, 4)):
        colours = {'enabled': True, 'color0': ramp((1, 0, 0), (1, 0, 0)), 'color1': ramp((0, 0, 1), (0, 0, 1))}
        e = bd_particles.emitter('made', system(CustomDataModule=colours), {'_AlphaExpression': said})
        assert e['alpha_erode'] == times and 'unread' not in e and 'alpha_cut' not in e
        assert 'alpha_2' in e, e


def test_a_lets_go_emitter_not_marked_to_fire_once_goes_on_every_so_often():
    """The world's effects (a torch, a mist) stand for good: one burst every `every` frames with no end."""
    on = block(floats=[(0x800, 1.0)], ints=[(0x7fc, 30), (0x808, 5)])
    e = lg_particles.kept_going(lg_particles.emitter('made', on), on)
    assert (e['loop'], e['every'], e['duration']) == (True, 6, 6)
    once = block(floats=[(0x800, 1.0)], ints=[(0x7fc, 30), (0x808, 5)], bytes_=[(0x7f0, 1)])
    e = lg_particles.kept_going(lg_particles.emitter('made', once), once)
    assert 'loop' not in e and e['duration'] == 30


def test_a_mesh_fired_once_in_a_placed_effect_stands_and_a_card_does_not():
    """A waterfall's body, a tower of light: fired once with a life of 100 frames, they were gone for good after them."""
    once = block(floats=[(0x800, 1.0)], ints=[(0x7fc, 30), (0x808, 5), (0x8b8, 100)], bytes_=[(0x7f0, 1)])
    e = lg_particles.kept_going(dict(lg_particles.emitter('made', once), mesh={}), once)
    assert (e['loop'], e['every'], e['duration']) == (True, 100, 100)
    assert 'loop' not in lg_particles.kept_going(lg_particles.emitter('made', once), once)


def test_a_colour_table_of_the_third_kind_gives_each_particle_one_colour_whole():
    """Its keys all stand at time 0 and the byte at 0x99c says 3: read as a table over the life, every particle took the last key."""
    keys = [(0x3c0 + 4 * i, v) for i, v in enumerate((1.0, 1.0, 1.0, 0.0, 0.0, 0.25, 1.0, 0.0))]
    held = block(floats=keys, ints=[(0x60, 2)], bytes_=[(0x99c, 3)])
    e = lg_particles.picked(lg_particles.emitter('made', held), held)
    assert e['colour_pick'] is True
    assert e['colour'] == [[0.0, 1.0, 1.0, 1.0], [0.5, 1.0, 1.0, 1.0], [0.5, 0.0, 0.25, 1.0], [1.0, 0.0, 0.25, 1.0]]
    plain = block(floats=keys, ints=[(0x60, 2)], bytes_=[(0x99c, 2)])
    assert 'colour_pick' not in lg_particles.picked(lg_particles.emitter('made', plain), plain)


def test_a_moves_own_emitter_takes_one_colour_of_that_table_for_each_particle_too():
    """The byte was asked for world effects only: a move's particles all took the last key's colour (JUMP KICK's rays white, not orange)."""
    keys = [(0x3c0 + 4 * i, v) for i, v in enumerate((1.0, 1.0, 1.0, 0.0, 0.0, 0.25, 1.0, 0.0))]
    held = block(floats=keys, ints=[(0x60, 2), (0x7f8, 100)], bytes_=[(0x99c, 3)])
    e = lg_particles.read(vfxb(held, block(ints=[(0x7f8, 100)])))[0]
    assert e.get('colour_pick') is True and len(e['colour']) == 4


def test_a_lets_go_emitters_byte_says_how_its_cards_stand():
    draw = lambda kind: lg_particles.emitter('made', block(bytes_=[(0x8aa, kind)], floats=[(0x9c0, 1.0), (0x9c4, 8.0)])).get('draw')      # a long card
    assert [draw(k) for k in (0, 2, 4, 5)] == [None, 'upright', 'flat', 'stretched']      # 5: its long side lies along its flight
    assert draw(3) == 'own'                                                               # in its emitter's own plane (the kind 'own')
    assert draw(6) == 'along'                     # its program lays it along its flight, on the level across it, never turned to the eye


def test_a_square_card_that_goes_along_its_flight_keeps_facing_the_eye():
    # A stream of flames was seen right with square cards standing upright to the eye (no turn of their own, the along-the-flight byte):
    # turned to lie along the flight they would show their sheet on its side. Only a card longer than wide says its own direction.
    def draw(size):
        return lg_particles.emitter('made', block(bytes_=[(0x8aa, 5)], floats=[(0x9c0 + 4 * i, v) for i, v in enumerate(size)])).get('draw')
    assert draw((5.0, 5.0, 5.0)) is None
    assert draw((1.0, 8.0, 1.0)) == 'stretched'


def test_a_square_or_wide_card_hung_along_its_flight_lies_along_it():
    """BUG-5e1a7c53: FIRE PUNCH's and ICE PUNCH's burst. Its streaks (36 wide, 27 high) and flames (50 by 50) hang by 0.4 of
    their height from their birth point, along their own height, and fly out from a circle. Stood to the eye, every one of them
    hung above its point: a fan, with nothing under the fist. Laid along its flight, each hangs outward: a star."""
    def draw(size, hang, speed):
        return lg_particles.emitter('made', block(bytes_=[(0x8aa, 5)], floats=[(0xd4, hang), (0x964, speed)]
                                                  + [(0x9c0 + 4 * i, v) for i, v in enumerate(size)])).get('draw')
    assert draw((36.0, 27.0, 18.0), 0.8, 0.5) == 'stretched'
    assert draw((50.0, 50.0, 50.0), 0.84, 0.5) == 'stretched'
    assert draw((50.0, 50.0, 50.0), 0.0, 0.5) is None      # no hang: the flames seen right keep facing the eye
    assert draw((50.0, 50.0, 50.0), 0.84, 0.0) is None     # it flies nowhere: no way to lie along


def test_a_materials_picture_is_placed_as_its_scale_offset_and_wrap_say():
    """Unity's sampling: the point uv * scale + offset, up from the bottom, wrapped (0 repeat, 1 clamp, 2 mirror). A quarter of a
    round glow, twice over and mirrored, is the whole glow: laid as it is, its bright corner and two straight edges show (seen: a red
    square and a fan of straight edges)."""
    from PIL import Image
    quarter = Image.new('RGBA', (2, 2), (0, 0, 0, 0))
    quarter.putpixel((1, 1), (255, 255, 255, 255))                                  # bright at the bottom right
    whole = bd_particles.placed(quarter, (2.0, 2.0), (0.0, 1.0), (2, 2))
    assert whole.size == (4, 4)
    assert [[whole.getpixel((x, y))[3] for x in range(4)] for y in range(4)] == [[0, 0, 0, 0], [0, 255, 255, 0], [0, 255, 255, 0], [0, 0, 0, 0]]
    half = Image.new('L', (2, 1))
    half.putpixel((1, 0), 255)
    assert [bd_particles.placed(half, (2.0, 1.0), (0.0, 0.0), (2, 1)).getpixel((x, 0)) for x in range(4)] == [0, 255, 255, 0]
    assert [bd_particles.placed(half, (2.0, 1.0), (0.0, 0.0), (0, 1)).getpixel((x, 0)) for x in range(4)] == [0, 255, 0, 255]
    assert [bd_particles.placed(half, (2.0, 1.0), (0.0, 0.0), (1, 1)).getpixel((x, 0)) for x in range(4)] == [0, 255, 255, 255]
    assert bd_particles.placed(quarter, (1.0, 1.0), (0.0, 0.0), (2, 2)) is quarter


def test_a_colour_the_file_holds_as_no_number_is_read_as_nothing():
    """Five moves' emitters hold "not a number" in one channel. It is read as 0, as a screen writes such a number (a reading, not
    the file's word; this test held the move until that reading was taken). Only that: a number without end still holds it."""
    import json
    for bad, held in ((float('nan'), False), (float('inf'), True)):
        record = {'minMaxState': 0, 'maxColor': {'r': 0.4, 'g': bad, 'b': 1.0, 'a': 1.0}}
        e = bd_particles.emitter('made', system(CustomDataModule={'enabled': True, 'color1': record}))
        assert ('colour state' in e.get('unread', ())) == held, bad
        assert e['colour_2'] == [[0.0, 0.4, 0.0, 1.0]]
        json.dumps([e[k] for k in e if k.startswith(('colour', 'alpha', 'tint'))], allow_nan=False)


def test_a_flipbook_whose_picture_the_material_scales_shows_in_each_frame_that_part_of_the_placed_picture():
    """(This test first held such a move: how the frame and the scale meet was taken for unread. It is Unity's order: the frame is
    cut first and the material's scale applied after, so the placed picture cut into the emitter's grid is what each frame shows.)
    A grid of 2 with a scale of 2 is no flipbook: each frame shows the whole picture."""
    from PIL import Image
    one = Image.new('L', (2, 1))
    one.putpixel((1, 0), 255)
    sheet = bd_particles.placed(one, (2.0, 1.0), (0.0, 0.0), (0, 0))
    assert [sheet.getpixel((x, 0)) for x in range(4)] == [0, 255, 0, 255]
    assert 'picture scale' not in bd_particles.HOLDS


def test_a_placed_picture_grows_no_wider_than_a_card_needs():
    from PIL import Image
    wide = bd_particles.placed(Image.new('L', (512, 64)), (8.0, 1.0), (0.0, 0.0), (0, 0))
    assert wide.size == (2048, 64)



def test_a_material_that_fades_by_how_it_faces_the_eye_holds_its_move():
    """The material says it ("on a fragment", two numbers) and does not say what the numbers are: until a picture bears a reading
    out, the move keeps our look (numbers 184, 412, 415, 428, 542, 684)."""
    assert bd_particles.holds('fresnel')
    assert bd_particles.holds(*bd_particles.emitter('made', system(), {'_FresnelAlphaType': 1.0})['unread'])
    assert 'fresnel' not in bd_particles.emitter('made', system(), {'_FresnelAlphaType': 0.0}).get('unread', ())


def test_a_fragment_fresnel_fades_the_part_between_its_two_numbers_by_the_view_angle():
    # `_FresnelAlphaRef` with type 1: the two numbers of the fade by how squarely the surface faces the eye, what the game draws as `view_fade`.
    e = bd_particles.emitter('made', system(), {'_FresnelAlphaType': 1.0, '_fresnel': [0.01, 0.3]})
    assert e['view_fade'] == [0.01, 0.3] and 'fresnel' not in e.get('unread', ())
    other = bd_particles.emitter('made', system(), {'_FresnelAlphaType': 2.0, '_fresnel': [0.0, 1.0]})
    assert 'view_fade' not in other and 'fresnel' in other['unread']


def test_a_pictures_repeat_and_slide_are_read_for_its_first_two_pictures():
    # Tail Whip, Sand Attack, String Shot, Confusion: a mesh wears a picture laid several times over it, sliding, and the second
    # picture moves on its own. Per picture: times across and down, then how far across and down it slides a frame.
    e = lg_particles.emitter('made', block(floats=[(0x2e0, 1.0), (0x2e4, 3.0), (0x330, 2.0), (0x334, 1.0), (0x310, -0.005), (0x314, -0.025)], bytes_=SWITCHED_ON))
    assert e['slide'] == [[1.0, 3.0, 0.0, 0.0], [2.0, 1.0, 0.005, 0.025]]
    plain = [(0x2e0, 1.0), (0x2e4, 1.0), (0x330, 1.0), (0x334, 1.0)]
    assert 'slide' not in lg_particles.emitter('made', block(floats=plain))
    assert 'slide' not in lg_particles.emitter('made', block())            # a picture that says nothing lies once and stands
    # only a mesh is drawn sliding: a card's is left out, so that no card is held for it
    assert 'slide' not in lg_particles.cards_stand({'slide': [[1.0, 1.0, 0.0, 0.1]] * 2})
    assert 'slide' in lg_particles.cards_stand({'slide': [[1.0, 1.0, 0.0, 0.1]] * 2, 'mesh': {}})


def test_an_emitter_without_depth_test_says_so():
    # Flash's glow (148) and Crunch's teeth (242) are laid over whatever stands before them; the byte at 0x899 is the depth test.
    assert lg_particles.emitter('made', block())['through'] is True
    assert 'through' not in lg_particles.emitter('made', block(bytes_=[(0x899, 1)]))


def test_an_emitter_says_how_far_toward_the_eye_it_is_drawn():
    # VINE WHIP's hit spark (30): placed at the foe's middle, its program draws it that far nearer the eye (0x0d8).
    assert lg_particles.emitter('made', block(floats=[(0xd8, 30.0)]))['toward_eye'] == 30.0
    assert lg_particles.emitter('made', block(floats=[(0xd8, -80.0)]))['toward_eye'] == -80.0
    assert 'toward_eye' not in lg_particles.emitter('made', block())


def test_a_half_turn_at_birth_turns_the_card_half_way_round():
    # Changed: this held the move. Crunch (242): the lower jaw's teeth are the upper's picture, born turned half way round about
    # the line of sight. The hold took Hyper Fang too, which was seen right, so the turn is played: the card's turn at birth.
    for turn in (3.14159, -3.14159):
        teeth = lg_particles.emitter('made', block(floats=[(0x708, turn)]))
        assert teeth['rotation'] == 3.1416 and 'unread' not in teeth
    for floats in ([], [(0x708, 0.7854)], [(0x700, 1.5708), (0x708, 3.14159)]):
        e = lg_particles.emitter('made', block(floats=floats))
        assert 'rotation' not in e and 'unread' not in e


def test_a_half_turn_the_player_cannot_give_holds_its_move():
    # moves-held-kinds (8 moves): a mesh born half turned. The player gives a mesh its whole start turn (`turn3`) since Brilliant
    # Diamond's meshes, so the half turn is written as one; a mesh that also turns by chance at birth is still held.
    e = lg_particles.half_turned({'rotation': 3.1416, 'mesh': {}})
    assert e['rotation'] == 3.1416 and 'turn3' not in e and 'unread' not in e
    e = lg_particles.half_turned({'rotation': 3.1416, 'turn_random': 0.5, 'mesh': {}})
    assert e['unread'] == ['starting half turn'] and bd_particles.holds('starting half turn')
    for drawn in ({}, {'draw': 'flat'}, {'draw': 'upright'}, {'draw': 'stretched'}):
        e = lg_particles.half_turned({'rotation': 3.1416, **drawn})
        assert 'unread' not in e and e['rotation'] == 3.1416 and 'turn3' not in e
    assert 'unread' not in lg_particles.half_turned({'mesh': {}})


def test_brilliant_diamonds_material_with_its_depth_test_off_says_so():
    # Imprison (286), Block (335) and Psycho Boost (354): _ZTest 0 is Unity's "no depth test"; 4 is the usual "less or equal".
    of = lambda numbers: bd_particles.emitter('made', system(), numbers).get('through', False)
    assert of({'_ZTest': 0.0}) is True
    assert of({'_ZTest': 4.0}) is False
    assert of({}) is False


def test_a_lets_go_emitter_says_its_colour_and_alpha_words_from_its_block(monkeypatch):
    """D-1668: the block says how the two colours and the picture meet (0x8f8) and how the alpha is made (0x8f9) with Brilliant
    Diamond's own numbers; three guesses of ours stood in their place."""
    monkeypatch.setattr(lg_particles, 'ON', frozenset(('colour', 'picture', 'mix', 'add', 'gain', 'cut', 'erode')))
    def of(colour, alpha):
        return lg_particles.emitter('made', block(floats=[(0x9b0, 1.0), (0x9b4, 0.5)], ints=[(0x6c, 0)], bytes_=[(0x8f8, colour), (0x8f9, alpha)]))

    added = of(3, 1)
    assert added['combine'] == 'add' and added['alpha_gain'] is True and 'colour_2' in added
    picture = of(1, 0)
    assert picture['combine'] == 'picture' and 'colour_2' not in picture and 'alpha_2' not in picture
    assert of(0, 0)['combine'] == 'colour'
    assert of(2, 2)['alpha_cut'] is True and of(2, 2)['mix'] is True
    assert of(2, 4)['alpha_erode'] == 4
    assert 'combine' in of(7, 0)['unread']


def test_a_lets_go_particle_file_says_every_word_its_block_holds():
    words = lg_particles.said(block(bytes_=[(0x8f8, 3), (0x8fa, 1), (0x903, 1), (0x995, 2)]))
    assert (words['_ColorTextureExpression'], words['_ColorTexture1BlendType'], words['_AlphaTexture0Channel'], words['_FresnelAlphaType']) == (3, 1, 1, 2)


def test_a_lets_go_particle_that_says_it_wears_away_does():
    """Alpha words 3 and 4 (the pictures' alpha less the first colour's, times one or four): the player draws them for Brilliant
    Diamond, so a Let's Go emitter that says so is worn too, with no switch of the test's."""
    of = lambda alpha: lg_particles.emitter('made', block(floats=[(0x9b0, 1.0), (0x9b4, 0.5)], bytes_=[(0x8f8, 2), (0x8f9, alpha)]))
    assert of(3)['alpha_erode'] == 1 and of(4)['alpha_erode'] == 4
    assert 'alpha_erode' not in of(0)


def test_a_kind_of_word_that_is_not_switched_on_changes_nothing(monkeypatch):
    """The words of a kind that is not in `lg_particles.ON` are read and change nothing."""
    monkeypatch.setattr(lg_particles, 'ON', frozenset())
    b = block(floats=[(0x9b0, 1.0), (0x9b4, 0.5)], bytes_=[(0x8f8, 3), (0x8f9, 1)])
    off = lg_particles.emitter('made', b)
    assert 'combine' not in off and 'alpha_gain' not in off and 'colour_2' in off
    monkeypatch.setattr(lg_particles, 'ON', frozenset(('gain',)))
    one = lg_particles.emitter('made', b)
    assert one['alpha_gain'] is True and 'combine' not in one


def test_a_lets_go_emitters_channels_and_joins_go_with_it_once_switched_on(monkeypatch):
    b = block(bytes_=[(0x8fa, 1), (0x903, 1), (0x8f8, 0)])
    monkeypatch.setattr(lg_particles, 'ON', frozenset())
    assert 'said' not in lg_particles.emitter('made', b)
    monkeypatch.setattr(lg_particles, 'ON', frozenset(('channel', 'join', 'colour')))
    words = lg_particles.emitter('made', b)['said']
    assert (words['_AlphaTexture0Channel'], words['_ColorTexture1BlendType'], words['_ColorTextureExpression']) == (1, 1, 0)
    monkeypatch.setattr(lg_particles, 'ON', frozenset(('join',)))
    assert '_AlphaTexture0Channel' not in lg_particles.emitter('made', b)['said']
    monkeypatch.setattr(lg_particles, 'ON', frozenset(('channel',)))
    assert 'picture channel' in lg_particles.emitter('made', block(bytes_=[(0x903, 9)]))['unread']


def test_a_lets_go_trails_alpha_runs_from_its_parts_head_to_its_tail(monkeypatch):
    """D-1668: a trail part's two numbers after its history and divide count are the strip's alpha at its head and at its tail."""
    plain = vfxb(block(ints=[(0x8b8, 40)]), block(ints=[(0x7f8, 100)]))
    for tag, size, at, head in ((b'EP02', 44, 0x14, 0x1c), (b'EP03', 132, 0x18, 0x20)):
        body = bytearray(size)
        struct.pack_into('<f', body, at, 10.0)
        struct.pack_into('<2f', body, head, 1.0, 0.0)
        monkeypatch.setattr(lg_particles, 'ON', frozenset())
        assert lg_particles.read(with_part(plain, tag, body))[0]['trail']['alpha'] == [[0.0, 1.0]]
        monkeypatch.setattr(lg_particles, 'ON', frozenset(('trail',)))
        assert lg_particles.read(with_part(plain, tag, body))[0]['trail']['alpha'] == [[0.0, 1.0], [1.0, 0.0]], tag


def test_a_brilliant_diamond_material_with_soft_particles_thins_where_the_scene_is_as_close_as_it_says():
    soft = {'_SoftParticlesEnabled': 1.0, '_SoftParticlesNearFadeDistance': 0.01, '_SoftParticlesFarFadeDistance': 0.25}
    got = bd_particles.emitter('made', system(), soft)
    assert got['soft'] == 0.25 and 'soft particle' not in got.get('unread', ())
    off = bd_particles.emitter('made', system(), dict(soft, _SoftParticlesEnabled=0.0))
    assert 'soft' not in off


def test_a_mesh_of_stand_one_says_it_faces_the_eye():
    one = block(bytes_=[(0x8aa, 1)])
    mesh = lg_particles.faces_eye({'mesh': {}, 'unread': ['picture channel', 'stand 1']}, one)
    assert mesh['stands'] == 'view' and mesh['unread'] == ['picture channel']
    assert lg_particles.faces_eye({'mesh': {}, 'unread': ['stand 1']}, one) == {'mesh': {}, 'stands': 'view'}
    # a card faces the eye already, and a mesh of another byte stands as it did
    assert lg_particles.faces_eye({'unread': ['stand 1']}, one) == {'unread': ['stand 1']}
    assert lg_particles.faces_eye({'mesh': {}}, block(bytes_=[(0x8aa, 2)])) == {'mesh': {}}


def test_a_card_whose_standing_is_not_known_says_so(monkeypatch):
    monkeypatch.setattr(lg_particles, 'ON', frozenset())
    e = lg_particles.emitter('made', block(bytes_=[(0x8aa, 7)], floats=[(0x704, 1.571)]))     # turned from the camera's yaw by its own angle
    assert 'stand 7' in e['unread'] and 'draw' not in e
    assert 'unread' not in lg_particles.emitter('made', block(bytes_=[(0x8aa, 2)]))
    own = block(bytes_=[(0x8aa, 3)])
    assert 'draw' not in lg_particles.emitter('made', own) and 'stand 3' in lg_particles.emitter('made', own)['unread']
    monkeypatch.setattr(lg_particles, 'ON', frozenset(('own',)))
    on = lg_particles.emitter('made', own)
    assert on['draw'] == 'own' and 'unread' not in on


def test_a_lets_go_mesh_turns_at_birth_about_its_own_axes():
    """A mesh's random turn about z is a turn about its own length, not about the upright (Thunderbolt's bolts, made along z, swung
    round and crossed the eye): the player is given the whole start turn (`turn3`). The emitter's own turn (0x788, by chance
    0x794) lies about x and y with the particle's (0x700, by chance 0x710) where the mesh is kept in the emitter's frame (stand byte
    3 to 6; here 3: a mesh that faces the eye takes none, test_lg_particles)."""
    own = lambda floats, stand=3, **e: lg_particles.own_turn({'mesh': {}, **e}, block(floats=floats, bytes_=[(0x8aa, stand)]))
    assert own([(0x718, 6.2832)], turn_random=6.2832)['turn3'] == [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]]
    lying = own([(0x788, 0.2618), (0x798, 3.1416)])['turn3']
    assert lying[0] == [0.2618, 0.0] and lying[1] == [3.1416, 2.0], 'any way round the upright, tipped as the emitter is'
    assert own([(0x714, 6.2832)])['turn3'][1] == [3.1416, 2.0], 'either way of the born angle, half the chance each'
    assert 'turn3' not in own([]), 'a mesh that is born as it was made is left so'
    assert 'turn3' not in lg_particles.own_turn({'turn_random': 1.0}, block(floats=[(0x798, 3.1416)])), 'a card turns on the screen'
    half = {'mesh': {}, 'turn3': [[0, 0], [0, 0], [3.1416, 3.1416]]}
    assert lg_particles.own_turn(dict(half), block(floats=[(0x798, 3.1416)])) == half





def test_a_circle_cut_in_equal_parts_throws_one_particle_to_each():
    """Shape 2 is the circle in equal parts, its number at 0x880: a burst is that many particles (Crunch's ring of spikes was one),
    where the mode at 0x874 is 0."""
    of = lambda shape, parts: lg_particles.emitter('made', block(bytes_=[(0x838, shape)], floats=[(0x800, 2.0)], ints=[(0x880, parts)]))['count']
    assert of(2, 8) == 16.0
    assert of(2, 0) == of(2, 1) == 2.0
    assert of(1, 8) == of(0, 8) == 2.0, 'the plain circle and the point have no parts'



def test_a_circle_whose_parts_are_taken_by_chance_or_in_turn_bears_its_count():
    """BUG-5e1a7bf6 (SUPERPOWER's bolts read as broad blades): the word at 0x874 says how a burst is dealt to the parts."""
    of = lambda mode: block(bytes_=[(0x838, 2)], floats=[(0x800, 2.0)], ints=[(0x880, 8), (0x874, mode)])
    reads = [lg_particles.emitter('made', of(m)) for m in (0, 1, 2)]
    assert [(e['count'], e['parts'], e.get('parts_pick')) for e in reads] == [(16.0, 8, None), (2.0, 8, 'chance'), (2.0, 8, 'next')]
    keys = bytes([1, 0, 0, 0]) + struct.pack('<II', 1, 0) + struct.pack('<4f', 3.0, 0.0, 0.0, 0.0)
    for mode, born in ((0, 24.0), (1, 3.0)):
        e = {}
        lg_particles.keyed(e, 'EATR', keys, of(mode))
        assert e['count_over'][0][1] == born, mode


def test_a_circles_start_by_chance_and_its_scatter_are_read():
    of = lambda arc, start, scatter: lg_particles.emitter('made', block(bytes_=[(0x838, 2), (0x839, start)], floats=[(0x800, 1.0), (0x840, arc), (0x84c, scatter)], ints=[(0x880, 3)]))
    assert of(6.2832, 1, 0.7854)['parts_start'] == 'chance' and of(6.2832, 1, 0.7854)['parts_scatter'] == 0.7854
    assert 'parts_start' not in of(1.57, 1, 0.0) and 'parts_start' not in of(6.2832, 0, 0.0) and 'parts_scatter' not in of(6.2832, 0, 0.0)


def test_superpowers_bolts_are_dealt_as_their_file_says():
    e = real_emitters('ew276', 'ew276_muzzle_under.ptcl')['Electric_Cylinder']
    assert (e['count'], e['parts'], e['parts_pick'], e['parts_start'], e['parts_scatter']) == (3.0, 3, 'chance', 'chance', 0.7854)
    plus = real_emitters('ew007', 'ew007_hit.ptcl')['srash_plus03']
    assert plus['count'] == 40.0 and 'parts_pick' not in plus


def test_thunderbolts_kinds_of_word_are_read():
    # The kinds THUNDERBOLT is drawn with.
    assert set(('colour', 'mix', 'add', 'gain', 'channel')) <= lg_particles.ON


def test_a_card_in_its_emitters_own_plane_is_read():
    # The kinds CRUNCH is drawn with.
    assert 'own' in lg_particles.ON


def test_a_meshs_spin_about_its_other_two_axes_is_read():
    # PAY DAY's coin: 0.0873 a frame about x, y and z, by chance 0.1396 either way; only z was read, so no coin ever tumbled.
    floats = [(0x720, 0.0873), (0x724, 0.0873), (0x728, 0.0873), (0x730, 0.1396), (0x734, 0.1396), (0x738, 0.1396)]
    e = lg_particles.emitter('koban', block(floats=floats))
    assert [[round(v, 4) for v in axis] for axis in e['spin_across']] == [[0.0873, 0.2792], [0.0873, 0.2792]]      # either way by 0.1396
    assert 'spin_across' not in lg_particles.emitter('card', block(floats=[(0x728, 0.0873)]))


def test_a_moving_emitters_keys_are_its_place():
    """An emitter with a movement of its own holds its place twice: as the place and in the keys (the two bites of ew158: 80 up,
    and a first key 80 up). Added, they stood it twice as far out: the smoke behind BILL at (14, 17.5) m of a room 14 by 12."""
    def one(place, key, world=False):
        plain = vfxb(block(floats=[(0x770 + 4 * i, v) for i, v in enumerate(place)]), block())
        keys = struct.pack('<III', 0, 2, 0) + struct.pack('<4f', *key, 0.0) + struct.pack('<4f', key[0], key[1] + 1.0, key[2], 30.0)
        return lg_particles.read(with_part(plain, b'EAET', keys), world=world)[0]
    for world in (False, True):
        assert one((0.0, 80.0, 0.0), (0.0, 80.0, 0.0), world)['path'] == [[0.0, 0.0, 80.0, 0.0], [30.0, 0.0, 81.0, 0.0]], world
        assert one((700.0, 50.0, 850.0), (700.0, 80.0, 900.0), world)['path'][0] == [0.0, 700.0, 80.0, 900.0], world
        # where the two differ the keys are still where it stands
        assert one((0.0, 10.0, 0.0), (0.0, 0.0, 400.0), world)['path'][0] == [0.0, 0.0, 0.0, 400.0], world


def test_a_moves_emitter_stands_at_its_own_place_and_turned_as_it_says():
    """HYPER BEAM's beam on the target: 4000 units out along z and half round about y, so it flies in; unread, it was born on the target and flew at the eye."""
    def one(direction, turn, place=(0.0, 0.0, 0.0), world=False):
        floats = [(0x96c + 4 * i, v) for i, v in enumerate(direction)] + [(0x788 + 4 * i, v) for i, v in enumerate(turn)] + [(0x770 + 4 * i, v) for i, v in enumerate(place)]
        return lg_particles.read(vfxb(block(floats=floats), block()), world=world)[0]
    beam = one((0.0, 0.0, 1.0), (0.0, 3.142, 0.0), place=(0.0, 0.0, 4000.0))
    assert beam['path'] == [[0, 0.0, 0.0, 4000.0]] and beam['tilt'] == [0.0, 3.142, 0.0]
    assert [round(v, 2) for v in beam['direction']] == [0.0, 0.0, -1.0]
    # streaks pushed down, turned a quarter about x: they lie along the beam, none stands on end; sparks pushed up go forward
    assert [round(v, 2) for v in one((0.0, -1.0, 0.0), (1.571, 0.0, 0.0))['direction']] == [0.0, 0.0, -1.0]
    assert [round(v, 2) for v in one((0.0, 1.0, 0.0), (1.571, 0.0, 0.0))['direction']] == [0.0, 0.0, 1.0]
    plain = one((0.0, 1.0, 0.0), (0.0, 0.0, 0.0))
    assert 'tilt' not in plain and 'path' not in plain
    # a placed effect's emitter is turned the same way (test_a_world_emitter_is_turned_as_its_file_says)
    torch = one((0.0, 1.0, 0.0), (1.571, 0.0, 0.0), world=True)
    assert [round(v, 2) for v in torch['direction']] == [0.0, 0.0, 1.0]


def test_a_brilliant_diamond_emitter_stands_where_its_transforms_put_it_and_turned_as_they_say(monkeypatch):
    import math
    from types import SimpleNamespace
    import bdsp_unity
    from moves import bd_particles

    def transform(game_object, father, p=(0, 0, 0), q=(0, 0, 0, 1), s=(1, 1, 1)):
        return {'m_GameObject': {'m_PathID': game_object}, 'm_Father': {'m_PathID': father}, 'm_LocalPosition': dict(zip('xyz', p)),
                'm_LocalRotation': dict(zip('xyzw', q)), 'm_LocalScale': dict(zip('xyz', s))}

    half = math.sqrt(0.5)
    trees = {
        # the root (placed by the move itself), a holder turned a quarter about y, the emitter a metre ahead of the holder
        'GameObject': {1: {'m_Name': 'root'}, 2: {'m_Name': 'holder'}, 3: {'m_Name': 'spray'}},
        'Transform': {11: transform(1, 0, p=(9, 9, 9)), 12: transform(2, 11, p=(0, 2, 0), q=(0, half, 0, half)),
                      13: transform(3, 12, p=(0, 0, 1), s=(2, 2, 2))},
        'ParticleSystem': {23: {'m_GameObject': {'m_PathID': 3}}},
    }

    class Bundles:
        def __init__(self, data):
            pass

        def of_type(self, kind):
            return [SimpleNamespace(path_id=i, tree=t) for i, t in trees.get(kind, {}).items()]

        def typetree(self, o):
            return o.tree

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    monkeypatch.setattr(bd_particles, 'emitter', lambda name, t, *held: {'name': name, 'size': [10, 10, 10], 'velocity': [0.0, 0.0, 5.0]})
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])
    one, = bd_particles.read(b'')
    # Unity's x is mirrored in the game: the place and the shape's turn are given mirrored; the velocity stays Unity's (the player mirrors it).
    assert one['path'] == [[0, -100.0, 200.0, 0.0]], 'the metre ahead is a metre to the side of the turned holder, 2 m up, in units'
    assert one['velocity'] == [5.0, 0.0, 0.0] and one['tilt'] == [0.0, round(-math.pi / 2, 4), 0.0]
    assert one['size'] == [20, 20, 20]


def test_a_particle_whose_file_cuts_its_alpha_is_cut():
    # D-1767: the word is on for every emitter that says it (the game draws `p.a - (1 - t.a) * 2`, nothing under half of t.a).
    e = lg_particles.emitter('made', block(bytes_=[(0x8f9, 2)]))
    assert e['alpha_cut'] is True
    assert 'alpha_cut' not in lg_particles.emitter('made', block())


def test_a_part_that_fades_with_the_view_angle_says_its_two_numbers():
    def of(kind, first, second):
        return lg_particles.emitter('made', block(floats=[(0x5c8, first), (0x5cc, second)], bytes_=[(0x995, kind)])).get('view_fade')

    assert of(2, 0.0, 2.0) == [0.0, 2.0]
    assert of(1, 1.0, 0.0) == [1.0, 0.0]
    assert of(2, 1.0, 0.3) == [1.0, 0.3]
    assert of(0, 1.0, 0.0) is None


def test_a_primitive_colour_of_one_leaves_the_particles_colour_out_and_keeps_its_alpha():
    """`_ColorPrimitiveChannel` 1 (`_COLORPRIMITIVECHANNEL_ONE`): white stands where the particle's colour stood (our reading)."""
    e = {'colour': [[0.0, 0.8, 0.6, 0.4]], 'colour_2': [[0.0, 0.5, 0.5, 0.5]], 'own_colours': True,
         'tint': [[0.0, 1.0, 0.5, 0.0]], 'tint_alpha': [[0.0, 0.25]], 'tint_low': [[0.0, 0.0, 0.0, 0.0]]}
    unread = set()
    bd_particles.primitive(e, {'_ColorPrimitiveChannel': 1.0}, unread)
    assert unread == set()
    assert e == {'colour': [[0.0, 0.8, 0.6, 0.4]], 'colour_2': [[0.0, 0.5, 0.5, 0.5]], 'tint_alpha': [[0.0, 0.25]]}


def test_a_primitive_colour_is_said_unread_where_the_colour_is_the_particles_own():
    """With no custom data the colour over life is the particle's colour: what stands in its place under ONE is not read."""
    e, unread = {'colour': [[0.0, 0.8, 0.6, 0.4]]}, set()
    bd_particles.primitive(e, {'_ColorPrimitiveChannel': 1.0}, unread)
    assert unread == {'primitive colour'} and e == {'colour': [[0.0, 0.8, 0.6, 0.4]]}
    unread = set()
    bd_particles.primitive(e, {'_ColorPrimitiveChannel': 0.0, '_ColorPrimitiveExpression': 0.0}, unread)
    assert unread == set()


def test_a_primitive_colour_of_the_alpha_dims_by_the_particles_own_alpha():
    # the shader's own name for channel 3 is ALPHA (`_COLORPRIMITIVECHANNEL_ALPHA`): the particle's alpha stands where its colour would
    e, unread = {'own_colours': True, 'tint': [[0.0, 1.0, 0.2, 0.2]], 'tint_alpha': [[0.0, 0.5], [1.0, 0.0]]}, set()
    bd_particles.primitive(e, {'_ColorPrimitiveChannel': 3.0}, unread)
    assert not unread and e['tint'] == [[0.0, 0.5, 0.5, 0.5], [1.0, 0.0, 0.0, 0.0]] and e['tint_alpha'] == [[0.0, 0.5], [1.0, 0.0]]
    plain, unread = {'own_colours': True}, set()
    bd_particles.primitive(plain, {'_ColorPrimitiveChannel': 3.0}, unread)
    assert not unread and 'tint' not in plain
    other, unread = {}, set()
    bd_particles.primitive(other, {'_ColorPrimitiveChannel': 3.0}, unread)
    assert unread == {'primitive colour'}


def test_every_word_of_the_primitive_colour_is_read_as_the_shader_names_it():
    """`_ColorPrimitiveChannel` Rgb, One, OneMinusRgb, Alpha, OneMinusAlpha and `_ColorPrimitiveExpression` Mul, Plus, Minus, as the
    shader's own property list names them."""
    def said(channel, expression, **more):
        e, unread = {'own_colours': True, 'combine': 'mix', 'colour': [[0.0, 0.5, 0.5, 0.5]], 'tint': [[0.0, 1.0, 0.25, 0.0]],
                     'tint_alpha': [[0.0, 0.25]], **more}, set()
        bd_particles.primitive(e, {'_ColorPrimitiveChannel': float(channel), '_ColorPrimitiveExpression': float(expression)}, unread)
        assert unread == set(), (channel, expression)
        return e.get('tint'), e.get('plus_colour'), e['colour']
    grey = [[0.0, 0.5, 0.5, 0.5]]
    assert said(2, 0) == ([[0.0, 0.0, 0.75, 1.0]], None, grey)
    assert said(4, 0) == ([[0.0, 0.75, 0.75, 0.75]], None, grey)
    assert said(0, 1) == (None, [[0.0, 1.0, 0.25, 0.0]], grey)
    assert said(0, 2) == (None, [[0.0, -1.0, -0.25, 0.0]], grey)
    assert said(3, 1) == (None, [[0.0, 0.25, 0.25, 0.25]], grey)
    assert said(4, 2) == (None, [[0.0, -0.75, -0.75, -0.75]], grey)
    assert said(1, 2) == (None, [[0.0, -1.0, -1.0, -1.0]], grey)
    assert said(2, 1, tint=[[0.0, 1.0, 1.0, 1.0]]) == (None, None, grey)          # nothing is added
    assert said(1, 1) == (None, None, [[0.0, 1.5, 1.5, 1.5]])                     # white added: one more on each colour
    low = {'tint_low': [[0.0, 0.0, 0.0, 0.0]]}
    e = {'own_colours': True, 'tint': [[0.0, 1.0, 0.25, 0.0]], **low}
    bd_particles.primitive(e, {'_ColorPrimitiveExpression': 1.0}, set())
    assert e['plus_colour_low'] == [[0.0, 0.0, 0.0, 0.0]] and 'tint_low' not in e


def test_the_reader_reads_a_primitive_colour_of_one():
    both = custom(color0={'minMaxState': 0, 'maxColor': one_colour(0.8, 0.6, 0.4), 'maxGradient': white_gradient()})
    e = bd_particles.emitter('made', system(CustomDataModule=both), {'_ColorTextureExpression': 2.0, '_ColorPrimitiveChannel': 1.0})
    assert 'primitive colour' not in e.get('unread', ()) and 'own_colours' not in e


def test_a_primitive_colour_that_is_added_is_added_to_both_colours():
    """`_ColorPrimitiveExpression` 1 (`_COLORPRIMITIVEEXPRESSION_PLUS`): where the particle's colour is white, one is added to each."""
    e, unread = {'colour': [[0.0, 1.0, 0.5, 0.0]], 'colour_2': [[0.0, 0.25, 0.5, 0.0]], 'combine': 'mix', 'own_colours': True}, set()
    bd_particles.primitive(e, {'_ColorPrimitiveExpression': 1.0}, unread)
    assert unread == set()
    assert (e['colour'], e['colour_2']) == ([[0.0, 2.0, 1.5, 1.0]], [[0.0, 1.25, 1.5, 1.0]])


def test_an_added_primitive_colour_takes_the_pictures_colour_away_or_is_added_to_what_is_finished():
    e, unread = {'colour': [[0.0, 1.0, 1.0, 1.0]], 'combine': 'picture', 'own_colours': True}, set()
    bd_particles.primitive(e, {'_ColorPrimitiveExpression': 1.0}, unread)
    assert unread == set() and (e['colour'], e['combine']) == ([[0.0, 2.0, 2.0, 2.0]], 'colour')
    for other in ({'combine': 'picture', 'bright': 0.5}, {'combine': 'add'}, {'combine': 'mix', 'tint': [[0.0, 1.0, 0.0, 0.0]]}):
        e, unread = dict({'colour': [[0.0, 1.0, 1.0, 1.0]], 'own_colours': True}, **other), set()
        added = other.get('tint', [[0.0, 1.0, 1.0, 1.0]])
        bd_particles.primitive(e, {'_ColorPrimitiveExpression': 1.0}, unread)
        assert unread == set() and e['colour'] == [[0.0, 1.0, 1.0, 1.0]] and e['plus_colour'] == added, other


def test_a_white_tint_is_no_tint_to_an_added_primitive_colour():
    """A colour over life that only fades the alpha is written as a tint of white: the particle's colour is white, and one is added."""
    e = {'colour': [[0.0, 1.0, 0.5, 0.0]], 'combine': 'mix', 'own_colours': True,
         'tint': [[0.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0]], 'tint_low': [[0.0, 1.0, 1.0, 1.0]]}
    unread = set()
    bd_particles.primitive(e, {'_ColorPrimitiveExpression': 1.0}, unread)
    assert unread == set() and e['colour'] == [[0.0, 2.0, 1.5, 1.0]]


def test_a_scenes_emitter_says_its_speed_outward_and_how_much_of_it_is_chance():
    """BILL's scene: a speed out from the emitter's upright axis at 0x97c, and at 0x98c the share of its first speed, in
    hundredths, that a card may lose by chance. Both only where the scene's own reading asks."""
    data = vfxb(block(floats=[(0x97c, 6.0), (0x98c, 80.0)]), block(ints=[(0x7f8, 100)]))
    one, two = lg_particles.read(data, first_speed=True)
    assert (one['outward'], one['speed_random']) == (6.0, 0.8)
    assert 'outward' not in two and 'speed_random' not in two
    plain = lg_particles.read(data)[0]
    # (the speed out from the axis is every emitter's: the game's own for a burst's spikes; the share by chance stays the scene's)
    assert plain['outward'] == 6.0 and 'speed_random' not in plain


def test_the_speed_out_from_the_axis_is_read():
    assert lg_particles.emitter('made', block(floats=[(0x97c, 0.15)]))['outward'] == 0.15
    assert 'outward' not in lg_particles.emitter('made', block())
    circle = lg_particles.emitter('made', block(floats=[(0x97c, 0.15)], ints=[(0x880, 5)], bytes_=[(0x838, 2)]))
    assert circle['parts'] == 5


def test_each_picture_of_a_lets_go_emitter_slides_by_its_own_sets_numbers():
    """The block holds a set for each picture, 0x50 long from 0x2c0: its slide a frame at its start, its times 0x20 on. The next
    picture's slide is not this one's."""
    e = lg_particles.emitter('made', block(floats=[(0x2c0, 0.0), (0x2c4, 0.5), (0x2e0, 5.0), (0x2e4, 1.0), (0x310, 0.25), (0x330, 3.0),
                                                   (0x334, 2.0), (0x360, 0.75)], bytes_=SWITCHED_ON))
    assert e['slide'] == [[5.0, 1.0, 0.0, -0.5], [3.0, 2.0, -0.25, 0.0]]


def test_each_pictures_place_is_read_from_its_own_set():
    # A picture's set is at 0x2c0 + 0x50 k: slide a frame, place at start, place by chance, times' change, times, times by chance, turn.
    b = block(floats=[(0x2c4, -0.036), (0x2d0, 1.0), (0x2d4, 1.0), (0x2e0, 1.0), (0x2e4, 1.0),
                      (0x310, 0.25), (0x318, 0.5), (0x330, 2.0), (0x334, 1.0), (0x340, 0.5)], bytes_=SWITCHED_ON)
    assert lg_particles.places_of(b) == [{'slide': [0.0, -0.036], 'chance': [1.0, 1.0]},
                                         {'slide': [0.25, 0.0], 'at': [0.5, 0.0], 'times': [2.0, 1.0], 'turn': [0.5, 0.0, 0.0]}, {}]


def test_the_third_pictures_set_is_read_at_0x360():
    b = block(floats=[(0x360, 0.125), (0x394, 1.5707964)], bytes_=SWITCHED_ON)
    assert lg_particles.places_of(b) == [{}, {}, {'slide': [0.125, 0.0], 'turn': [0.0, 1.5708, 0.0]}]


def test_pictures_that_lie_once_and_stand_are_given_no_place():
    assert lg_particles.places_of(block(floats=[(0x2e0, 1.0), (0x2e4, 1.0), (0x330, 1.0), (0x334, 1.0)])) is None
    assert lg_particles.places_of(block()) is None


def striped(expression, colour_0, colour_1, custom_data=None, **over):
    """A system whose material says stripe, with the material's two colours."""
    t = system(CustomDataModule=custom_data or {'enabled': False}, **over)
    words = {'_ColorTextureExpression': float(expression), '_keywords': {'_STRIPEENABLED_ON'}, '_stripe': [colour_0, colour_1]}
    return bd_particles.emitter('made', t, words)


def one_key(r, g, b, a=1.0):
    return {'minMaxState': 0, 'maxColor': one_colour(r, g, b, a)}


def test_a_stripe_switch_is_no_unread_keyword():
    assert bd_particles.unknown_keywords({'_STRIPEENABLED_ON'}) == set()


def test_a_striped_material_takes_its_own_two_colours_not_the_custom_data():
    data = {'enabled': True, 'color0': one_key(1.0, 0.9524, 0.702), 'color1': one_key(1.0, 0.7094, 0.298)}
    e = striped(2, (1.0, 1.0, 1.0, 1.0), (1.0, 0.6053, 0.0433, 1.0), data)
    assert e['colour'] == [[0.0, 1.0, 1.0, 1.0]] and e['alpha'] == [[0.0, 1.0]]
    assert e['colour_2'] == [[0.0, 1.0, 0.6053, 0.0433]] and e['combine'] == 'mix' and e['mix'] is True
    assert not e.get('unread')


def test_a_striped_meshs_colour_over_life_is_counted_once():
    keys = {'m_NumColorKeys': 1, 'm_NumAlphaKeys': 2, 'key0': one_colour(0.7605, 0.7233, 0.6878, 1.0),
            'key1': one_colour(0.7605, 0.7233, 0.6878, 0.0), 'ctime0': 0, 'atime0': int(0.33 * 65535), 'atime1': 65535}
    data = {'enabled': True, 'color0': {'minMaxState': 1, 'maxGradient': keys}}
    e = striped(1, (1.0, 1.0, 1.0, 1.0), (0.0, 0.0, 0.0, 1.0), data,
                ColorModule={'enabled': True, 'gradient': {'minMaxState': 1, 'maxGradient': keys}})
    assert e['colour'] == [[0.0, 1.0, 1.0, 1.0]] and e['alpha'] == [[0.0, 1.0]] and 'colour_2' not in e
    assert e['tint'] == [[0.0, 0.7605, 0.7233, 0.6878]]
    assert e['tint_alpha'] == [[0.0, 1.0], [0.33, 1.0], [1.0, 0.0]]                 # (held from the start to its first key)


def test_the_first_stripe_colours_alpha_is_the_alpha():
    e = striped(2, (1.0, 1.0, 1.0, 0.2), (0.0, 0.0, 0.0, 1.0))
    assert e['alpha'] == [[0.0, 0.2]]


def trail_of(more=None, turned=None):
    trail = {'enabled': True, 'mode': 0, 'ratio': 1.0, 'lifetime': constant(0.5), 'widthOverTrail': constant(1.0), **(more or {})}
    return bd_particles.emitter('made', system(TrailModule=trail), turned=turned)


def four_keys(colours, colour_times, alphas, alpha_times):
    keys = {'key%d' % k: one_colour(*colours[k], a=alphas[k]) for k in range(4)}
    times = {'ctime%d' % k: int(colour_times[k] * 65535) for k in range(4)}
    times.update({'atime%d' % k: int(alpha_times[k] * 65535) for k in range(4)})
    return {'minMaxState': 1, 'maxGradient': {'m_NumColorKeys': 4, 'm_NumAlphaKeys': 4, **keys, **times}}


def test_a_trails_colour_over_its_particles_life_is_read():
    aging = four_keys([(0.0, 0.0, 0.0), (0.2846, 0.0, 1.0), (1.0, 0.0, 0.6998), (0.0, 0.0, 0.0)], [0.0, 0.12, 0.28, 0.5],
                      [0.0, 0.2647, 1.0, 0.0], [0.0, 0.21, 0.68, 1.0])
    got = trail_of({'colorOverLifetime': aging})['trail']['over_life']
    assert [k[1:] for k in got['colour']] == [[0.0, 0.0, 0.0], [0.2846, 0.0, 1.0], [1.0, 0.0, 0.6998], [0.0, 0.0, 0.0]]
    assert [round(k[0], 2) for k in got['alpha']] == [0.0, 0.21, 0.68, 1.0] and [k[1] for k in got['alpha']] == [0.0, 0.2647, 1.0, 0.0]
    white = {'minMaxState': 0, 'maxColor': one_colour(1.0, 1.0, 1.0)}
    assert 'over_life' not in trail_of({'colorOverLifetime': white})['trail'] and 'over_life' not in trail_of()['trail']


def test_a_trails_picture_lies_and_starts_as_its_component_turns_it():
    quarter = 1.570796
    for turned, lay, first in (((quarter, 1.0, -1.0), 'across', 'tail'), ((-quarter, 1.0, 1.0), 'across', 'tail'),
                               ((quarter, 1.0, 1.0), 'across', None), ((-quarter, 1.0, -1.0), 'across', None),
                               ((0.0, 1.0, 1.0), None, None), (None, None, None)):
        trail = trail_of(turned=turned)['trail']
        assert (trail.get('lay'), trail.get('first')) == (lay, first), turned
    scaled = trail_of(turned=(quarter, 1.0, -0.94))
    assert scaled['trail']['scale'] == [1.0, 0.94] and not scaled.get('unread')
    assert 'scale' not in trail_of(turned=(quarter, 1.0, -1.0))['trail']


def test_a_primitive_alpha_of_one_or_red_leaves_the_particles_alpha_out():
    """`_AlphaPrimitiveChannel` 2 (ONE) puts 1 where the particle's own alpha stood; 1 (R) puts its colour's red there (the names in
    the shader's keywords; what they do is our reading)."""
    e = {'own_colours': True, 'alpha': [[0.0, 0.5]], 'tint': [[0.0, 0.8, 1.0, 1.0]], 'tint_alpha': [[0.0, 0.25]], 'tint_alpha_low': [[0.0, 0.0]]}
    unread = set()
    bd_particles.words(e, {'_AlphaPrimitiveChannel': 2.0}, unread)
    assert unread == set() and 'tint_alpha' not in e and 'tint_alpha_low' not in e and e['alpha'] == [[0.0, 0.5]]
    e = {'own_colours': True, 'tint': [[0.0, 0.8, 1.0, 1.0]], 'tint_alpha': [[0.0, 0.25]]}
    bd_particles.words(e, {'_AlphaPrimitiveChannel': 1.0}, unread)
    assert unread == set() and e['tint_alpha'] == [[0.0, 0.8]]


def test_an_added_primitive_alpha_of_a_white_particle_makes_it_solid_and_is_unread_otherwise():
    """`_AlphaPrimitiveExpression` 1 (PLUS): the particle's alpha is added; where that is 1 the sum is never under 1."""
    e, unread = {'own_colours': True}, set()
    bd_particles.words(e, {'_AlphaPrimitiveExpression': 1.0}, unread)
    assert unread == set() and e['solid'] is True
    e = {'own_colours': True, 'tint': [[0.0, 1.0, 1.0, 1.0]], 'tint_alpha': [[0.0, 0.25], [1.0, 1.0]]}
    bd_particles.words(e, {'_AlphaPrimitiveExpression': 1.0}, unread)
    assert unread == set() and e['plus_alpha'] == [[0.0, 0.25], [1.0, 1.0]] and 'tint_alpha' not in e
    # With no custom data the particle's alpha is the alpha itself: what would stand in its place is not read.
    e, unread = {'alpha': [[0.0, 0.5]]}, set()
    bd_particles.words(e, {'_AlphaPrimitiveChannel': 2.0}, unread)
    assert unread == {'primitive alpha'}


def test_every_word_of_the_primitive_alpha_is_read_as_the_shader_names_it():
    """`_AlphaPrimitiveChannel` Alpha, R, One, OneMinusAlpha, OneMinusR and `_AlphaPrimitiveExpression` Mul, Plus, Minus, as the
    shader's own property list names them."""
    def said(channel, expression):
        e, unread = {'own_colours': True, 'tint': [[0.0, 0.8, 1.0, 1.0]], 'tint_alpha': [[0.0, 0.25]]}, set()
        bd_particles.words(e, {'_AlphaPrimitiveChannel': float(channel), '_AlphaPrimitiveExpression': float(expression)}, unread)
        assert unread == set(), (channel, expression)
        return e.get('tint_alpha'), e.get('plus_alpha'), e.get('solid')
    assert said(3, 0) == ([[0.0, 0.75]], None, None)
    assert said(4, 0) == ([[0.0, 0.2]], None, None)
    assert said(0, 2) == (None, [[0.0, -0.25]], None)
    assert said(1, 1) == (None, [[0.0, 0.8]], None)
    assert said(2, 1) == (None, None, True)
    assert said(2, 2) == (None, [[0.0, -1.0]], None)
    assert said(4, 1) == (None, [[0.0, 0.2]], None)
    # The colour's ALPHA word still sees the particle's own alpha, whatever the alpha word made of it.
    e = {'own_colours': True, 'tint': [[0.0, 0.8, 1.0, 1.0]], 'tint_alpha': [[0.0, 0.25]]}
    floats = {'_AlphaPrimitiveChannel': 2.0, '_ColorPrimitiveChannel': 3.0}
    bd_particles.words(e, floats, set())
    bd_particles.primitive(e, floats, set())
    assert e['tint'] == [[0.0, 0.25, 0.25, 0.25]] and 'particle_alpha' not in e


def test_the_reading_of_a_primitive_alpha_can_be_switched_off():
    from moves import lg_particles
    on = lg_particles.ON
    try:
        lg_particles.ON = on - {'primitive_alpha'}
        e, unread = {'own_colours': True}, set()
        bd_particles.words(e, {'_AlphaPrimitiveChannel': 2.0}, unread)
        assert unread == {'primitive alpha'}
    finally:
        lg_particles.ON = on


def test_a_cards_hang_is_half_the_offset_word_and_can_be_switched_off(monkeypatch):
    # 0x0d0 and 0x0d4 beside the toward-eye word: Brilliant Diamond's twin teeth say their `pivot` is half that word.
    b = block(floats=[(0xd0, 0.5), (0xd4, 1.0)])
    assert lg_particles.emitter('made', b)['pivot'] == [0.25, 0.5, 0.0]
    assert 'pivot' not in lg_particles.emitter('made', block())
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'card_hang'})
    assert 'pivot' not in lg_particles.emitter('made', b)


def test_the_program_says_about_the_middle():
    """The vertex program takes half a picture off the place before the file's times and puts it back after; another only multiplies."""
    head = 'LDC.F32X4 R3, buf6[736];\n'
    middle = head + 'MAD.F32 R0.y, R4, R0, {-0.5, 0, 0, 0}.x;\nMAD.F32 R0.y, R0, R0.w, -R2;\nADD.F32 result.attrib[2].y, R0, {0.5, 0, 0, 0}.x;\n'
    corner = head + 'MUL.F32 R0.y, R4, R0;\nMAD.F32 result.attrib[2].y, R0, R0.w, -R2;\n'
    assert lg_program.about_middle(middle) and not lg_program.about_middle(corner)
    assert not lg_program.about_middle(None) and not lg_program.about_middle(middle.replace('736', '720'))
    assert not lg_program.about_middle(middle, 816)


def test_mesh_parts_born_together_say_whose_chance_turn_is_theirs(monkeypatch):
    """Mesh parts of one file with the same birth numbers and the same turn by chance: each after the first says the first
    (the grouping is this game's reading; no seed word of the file's was found)."""
    part = lambda **more: dict({'mesh': {}, 'count': 1.0, 'every': 4, 'delay': 0, 'duration': 20, 'life': 5}, **more)
    turned = block(floats=[(0x718, 6.283)])
    still = block()
    out = [part(), part(), part(life=6), {k: v for k, v in part().items() if k != 'mesh'}, part()]
    lg_particles.born_together(out, [turned, turned, turned, turned, still])
    assert [e.get('turns_with') for e in out] == [None, 0, None, None, None]
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'born_together'})
    out = [part(), part()]
    lg_particles.born_together(out, [turned, turned])
    assert [e.get('turns_with') for e in out] == [None, None]


def test_the_reader_asks_which_parts_are_born_together(monkeypatch):
    asked = []
    monkeypatch.setattr(lg_particles, 'born_together', lambda out, blocks: asked.append((len(out), [len(b) for b in blocks])))
    lg_particles.read(vfxb(block(), block()))
    assert asked == [(2, [lg_particles.BLOCK] * 2)]


def test_rows_of_one_set_that_hold_one_at_0x757_say_whose_chance_numbers_are_theirs(monkeypatch):
    """A covering emitter and its added copy hold 1 there: born at the same places (a reading)."""
    one, none, two = block(bytes_=[(0x757, 1)]), block(), block(bytes_=[(0x757, 2)])
    shares = lambda a, b: [e.get('shares') for e in lg_particles.read(vfxb(a, b))]
    assert shares(one, one) == [None, 0]
    assert shares(none, one) == [None, None]
    assert shares(one, two) == [None, None]
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'born_alike'})
    assert shares(one, one) == [None, None]


def test_times_a_parts_own_program_never_reads_are_not_applied():
    """A mesh's program takes each picture's times from that picture's own set; a set it never takes lays its picture once."""
    slide = lambda: {'slide': [[2.0, 1.0, 0.0, 0.0], [3.0, 2.0, 0.25, 0.0]]}
    second = 'LDC.F32X4 R0, buf6[768];\nLDC.F32X4 R4, buf6[816];\nLDC.F32X2 R8, buf6[784];\n'
    first = 'LDC.F32 R4.y, buf6[740];\nLDC.F32X2 R6, buf6[784];\n'
    assert [lg_program.reads_times(second, at) for at in (736, 816)] == [False, True]
    assert lg_program.reads_times(first) and not lg_program.reads_times(first, 816)
    for vertex, left in ((second, [[1.0, 1.0, 0.0, 0.0], [3.0, 2.0, 0.25, 0.0]]), (first, [[2.0, 1.0, 0.0, 0.0], [1.0, 1.0, 0.25, 0.0]]),
                         (None, slide()['slide'])):     # no program read: the file's numbers as they stand
        e = slide()
        lg_particles.times_read(e, vertex)
        assert e['slide'] == left, vertex


def test_the_reader_asks_each_meshs_program_which_times_it_reads(monkeypatch):
    asked = []
    monkeypatch.setattr(lg_particles, '_meshes', lambda data, flat: {0: {'uv': []}})
    monkeypatch.setattr(lg_particles, 'times_read', lambda e, vertex: asked.append(vertex))
    lg_particles.read(vfxb(block(), block()))
    assert asked == [None, None]


def test_a_speed_limit_of_nothing_takes_the_files_share_off_every_step():
    def limited(dampen=0.12, limit=0.0, separate=False, drag=0.0):
        return system(ClampVelocityModule={'enabled': True, 'separateAxis': separate, 'magnitude': constant(limit), 'dampen': dampen, 'drag': constant(drag)})
    e = bd_particles.emitter('splash', limited())
    assert e['drag'] == 0.88 and e['damps_all'] is True
    for other in (limited(dampen=0.0), limited(limit=2.0), limited(separate=True), limited(drag=0.5), system()):
        assert 'damps_all' not in bd_particles.emitter('x', other)


def test_a_child_born_where_its_parents_particle_hits_the_floor():
    """EARTHQUAKE's stones meet one plane, lose their whole life there and give three bits of dust at the spot (a sub-emitter at
    the collision, type 1). The parent's record holds that plane's height as `floor`: its child is born as the particle ends
    there."""
    sub = {'emitter': {'m_FileID': 0, 'm_PathID': 2}, 'type': 1, 'properties': 0, 'emitProbability': 1.0}
    def read(floor):
        parent = system(SubModule={'enabled': True, 'subEmitters': [sub]},
                        CollisionModule={'enabled': True, 'type': 0, 'm_EnergyLossOnCollision': constant(1.0)})
        records = [(i, t, bd_particles.emitter(str(i), t)) for i, t in ((1, parent), (2, system()))]
        if floor is not None:
            records[0][2]['floor'] = floor
        return bd_particles.children(records)
    stone, dust = read(-50.0)
    assert 'sub-emitter' not in stone.get('unread', ())
    assert dust['born_of'] == {'emitter': 0, 'at': 1.0, 'hit': True, 'inherit': []}
    # with no plane read (a world's collision, or particles that bounce on) the child is still not played
    stone, dust = read(None)
    assert 'sub-emitter' in stone['unread'] and 'born_of' not in dust


def test_one_level_plane_that_takes_a_particles_whole_life_is_its_floor():
    def module(loss=1.0, kind=0, planes=(7,)):
        return dict({'enabled': True, 'type': kind, 'm_EnergyLossOnCollision': constant(loss)},
                    **{'plane%d' % k: {'m_PathID': p} for k, p in enumerate(planes)})
    level = {7: ([0.0, -0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0]), 8: ([0.0] * 3, [0.7071, 0.0, 0.0, 0.7071], [1.0] * 3)}
    assert bd_particles.floor_of(module(), level) == -50.0
    for other in (module(loss=0.5), module(kind=1), module(planes=(8,)), module(planes=(7, 8)), module(planes=())):
        assert bd_particles.floor_of(other, level) is None


def test_one_level_plane_that_keeps_part_of_a_particles_life_is_a_floor_it_bounces_on():
    """HAIL's stones meet one plane, lose a tenth of their life there and keep an eighth of their speed: they hop on the ground and
    lie there. Flown on through it they were out of sight a few frames after they came down, and almost none was seen."""
    def module(loss=0.1, dampen=0.0, planes=(7,)):
        return dict({'enabled': True, 'type': 0, 'm_EnergyLossOnCollision': constant(loss), 'm_Bounce': constant(0.12), 'm_Dampen': constant(dampen)},
                    **{'plane%d' % k: {'m_PathID': p} for k, p in enumerate(planes)})
    level = {7: ([0.0, -0.5, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0])}
    assert bd_particles.bounce_of(module(), level) == (-50.0, [0.12, 0.1])
    # a plane that takes the whole life ends them (floor_of); one that slows them along it is not read
    for other in (module(loss=1.0), module(dampen=0.5), module(planes=())):
        assert bd_particles.bounce_of(other, level) is None


def test_a_mesh_that_faces_the_eye_takes_no_turn_of_its_emitter():
    """The stat rise's rings (stand byte 7) stood upright: the emitter's quarter turn places their births and does not turn them."""
    floats = [(0x788, -1.5708), (0x710, 0.349), (0x714, 6.283), (0x718, 0.524)]
    for stand in (0, 2, 7):
        got = lg_particles.own_turn({'mesh': {}, 'tilt': [-1.5708, 0.0, 0.0]}, block(floats=floats, bytes_=[(0x8aa, stand)]))
        assert got['turn3'][0] == [0.1745, 2.0] and got['tilt'] == [-1.5708, 0.0, 0.0], stand


def test_a_mesh_in_its_emitters_plane_keeps_the_emitters_turn():
    floats = [(0x788, -1.5708), (0x710, 0.349)]
    for stand in (3, 4, 5, 6):
        got = lg_particles.own_turn({'mesh': {}}, block(floats=floats, bytes_=[(0x8aa, stand)]))
        assert got['turn3'][0][0] == round(-1.5708 + 0.1745, 4), stand


def test_a_line_of_births_says_its_length_along_the_emitters_z():
    """Let's Go keeps a line's length on z (the stat rise's: 1, 1, 354); laid on x it was a line 1 long, and every ring at one place."""
    e = lg_particles.emitter('made', block(bytes_=[(0x838, 12)], floats=[(0x85c, 1.0), (0x860, 1.0), (0x864, 354.0)]))
    assert e['shape'] == 'line_z' and e['radius'] == [1.0, 1.0, 354.0]
    assert lg_particles.emitter('made', block(bytes_=[(0x838, 13)]))['shape'] == 'line_z'


def test_a_cone_volumes_length_is_scaled_with_its_shape():
    # SANDSTORM: a shape scaled by 0.01 says radius 1200 and length 400: 12 m across and 4 m long, not 400 m.
    shape = {'enabled': True, 'type': 8, 'radius': {'value': 1200.0}, 'length': 400.0, 'angle': 0.0, 'm_Scale': {'x': 0.01, 'y': 0.01, 'z': 0.01}}
    e = bd_particles.emitter('made', system(ShapeModule=shape))
    assert e['length'] == 400.0 and e['radius'] == [1200.0, 1200.0, 1200.0]


def test_a_box_is_its_shapes_scale_across_whatever_its_radius_says():
    # Unity's box is a cube of one unit laid out by the shape's scale; its radius is no part of it (SWIFT's kind: radius 14.29).
    for radius in (0.0, 1.0, 14.29):
        shape = {'enabled': True, 'type': 5, 'radius': {'value': radius}, 'm_Scale': {'x': 1.0, 'y': 0.2, 'z': 0.5}}
        assert bd_particles.emitter('made', system(ShapeModule=shape))['radius'] == [50.0, 10.0, 25.0], radius


def test_a_meshs_picture_slides_the_way_its_program_takes_it():
    """The program reads a picture at `uv x times - (start + slide x age)`; the player adds its own step, so the made step is the
    file's, taken away. A mesh whose foot reads 1 and top 0 (a flame, a fountain's jet) and says -0.025 down then shows each
    feature higher every frame: it rises."""
    e = lg_particles.emitter('made', block(floats=[(0x2e0, 1.0), (0x2e4, 1.0), (0x314, -0.025), (0x330, 1.0), (0x334, 1.0)], bytes_=SWITCHED_ON))
    step = e['slide'][1][3]
    feature = 0.8                                   # a place in the picture
    seen = [feature - step * age for age in (0, 10)]      # the mesh place that reads it: place + step x age = feature
    assert seen[1] < seen[0], seen                  # toward 0, the top


def test_a_field_that_draws_particles_to_the_middle_is_read():
    """PSYCHIC's ball_fly: born 1.8 m out (3.6 as the move scales it) and drawn in by its `FCOV` field (the share of the way to the
    middle covered each frame at byte 16). Unread, they stayed out among the trees as solid discs; and drawn in, they keep their
    depth test ."""
    import struct
    field = bytearray(200)
    struct.pack_into('<f', field, 16, 0.0915)
    e = {'shape': 'ball', 'blend': 'add', 'radius': [180.0] * 3}
    lg_particles.converged(e, bytes(field))
    assert e['converge'] == 0.0915
    assert 'converge' not in lg_particles.converged({}, bytes(200))


def test_a_cards_place_names_its_pictures_copies():
    """A slot's repeat byte 3 draws the picture twice each way: the card's place says so, so that it is laid about the first
    copy's middle (the faint's white square)."""
    e = lg_particles.places_of(block(floats=[(0x2e0, 0.1), (0x2e4, 0.1)], bytes_=[(0xa54, 3), (0xa53, 1)]))
    assert e[0]['copies'] == [2, 2] and e[1:] == [{}, {}]
    assert 'copies' not in lg_particles.places_of(block(floats=[(0x2e0, 0.1), (0x2e4, 0.1)], bytes_=[(0xa53, 1)]))[0]
    assert lg_particles.places_of(block(bytes_=[(0xa54, 3)])) is None, 'a picture that stands whole needs no place'


def test_a_card_takes_only_the_sets_its_program_reads():
    where = [{'slide': [0.0, 0.3], 'times': [0.1, 0.1], 'turn': [0.0, 6.28, 0.0]}, {}, {}]
    read = lg_particles.read_places(where, 'LDC.F32X4 R1, buf6[704]; LDC.F32X4 R4, buf6[736];')
    assert read[0] == {'slide': [0.0, 0.3], 'times': [0.1, 0.1]}
    assert lg_particles.read_places(where, 'LDC.F32X4 R1, buf6[752];')[0] == {'turn': [0.0, 6.28, 0.0]}


def test_an_emitter_born_on_a_mesh_is_born_at_its_points():
    """EARTHQUAKE was held whole for this: its stones and smoke are born on a flat mesh of its own file."""
    import struct
    from moves import lg_particles as L
    block = bytearray(0x900)
    struct.pack_into('<Q', block, L.BIRTH_MESH, 7)
    meshes = {7: {'pos': [[-400.0, 0.0, 30.0], [400.0, 0.0, -30.0]]}}
    e = {'shape': 'mesh', 'speed': 0.0, 'radius': [80.0, 80.0, 80.0], 'push': 3.0}
    L.born_on(e, block, meshes)
    assert e['shape'] == 'points' and e['radius'] == [1.0, 1.0, 1.0]
    assert e['points'] == [[-400.0, 0.0, 30.0, 0.0, 0.0, 0.0], [400.0, 0.0, -30.0, 0.0, 0.0, 0.0]]
    for held, found in (({'shape': 'mesh', 'speed': 3.0}, meshes), ({'shape': 'mesh', 'speed': 0.0}, {})):
        L.born_on(held, block, found)
        assert held['shape'] == 'mesh', 'the ways of its points, or the mesh itself, are not read'


def test_a_world_emitter_is_turned_as_its_file_says():
    def read(world, turn, own=False):
        floats = [(0x810, 1.0)] + [(0x970 - 4 * 2 + 4 * i, v) for i, v in enumerate((0.0, 1.0, 0.0))]
        floats += [(0x788 + 4 * i, v) for i, v in enumerate(turn)]
        return lg_particles.read(vfxb(block(floats=floats, bytes_=[(0x8aa, 3)] if own else []), block()), world=world)[0]
    assert read(True, (0.0, 1.5708, 0.0))['tilt'] == [0.0, 1.5708, 0.0]
    assert [round(v, 4) for v in read(True, (-0.6109, 0.0, 0.0), own=True)['plane']] == [-0.6109, 0.0, 0.0]
    # a move's card keeps its plane's turn too (BUG-5e1a7bfd, PSYBEAM's lines); a card of no plane has none
    assert [round(v, 4) for v in read(False, (-0.6109, 0.0, 0.0), own=True)['plane']] == [-0.6109, 0.0, 0.0]
    assert 'plane' not in read(True, (-0.6109, 0.0, 0.0))


def test_a_world_part_marked_never_to_die_is_born_once_and_stays():
    def read(endless):
        made = block(ints=[(0x8b8, 100)], bytes_=[(0x7f0, 1), (0x8a8, endless)])
        return lg_particles.read(vfxb(made, block()), world=True)[0]
    assert read(1)['endless'] is True and 'loop' not in read(1)
    assert 'endless' not in read(0) and 'loop' not in read(0)


def test_an_emitter_born_on_a_mesh_flies_out_the_way_each_point_faces():
    """EXPLOSION's dust: born on a mesh, with a speed out of it."""
    import struct
    from moves import lg_particles as L
    assert L.ten_bits(511 | (513 << 10)) == [1.0, -1.0, 0.0]
    block = bytearray(0x900)
    struct.pack_into('<Q', block, L.BIRTH_MESH, 7)
    e = {'shape': 'mesh', 'speed': 3.0}
    L.born_on(e, block, {7: {'pos': [[1.0, 2.0, 3.0]], 'normal': [[0.0, 1.0, 0.0]]}})
    assert e['shape'] == 'points' and e['points'] == [[1.0, 2.0, 3.0, 0.0, 1.0, 0.0]]


def test_an_emitter_whose_mesh_the_file_does_not_name_is_born_on_the_files_only_mesh():
    """SURF's drops name a mesh no file holds; their file draws one, the wave."""
    import struct
    from moves import lg_particles as L
    block = bytearray(0x900)
    struct.pack_into('<Q', block, L.BIRTH_MESH, 9)
    only = {7: {'pos': [[1.0, 2.0, 3.0]]}}
    for meshes, shape in ((only, 'points'), ({**only, 8: only[7]}, 'mesh')):
        e = {'shape': 'mesh', 'speed': 0.0}
        L.born_on(e, block, meshes)
        assert e['shape'] == shape


def test_nothing_of_what_is_behind_under_an_alpha_test_is_a_cut_out_that_replaces():
    def read(**floats):
        return bd_particles.emitter('made', system(), material=dict(_SrcColor=5.0, _DestColor=0.0, _BlendOpColor=0.0, **floats))
    cut = read(_AlphaTest=7.0, _AlphaRef=0.5)
    assert (cut['blend'], cut['solid'], cut['alpha_ref']) == ('over', True, 0.5)
    assert 'alpha_ref' not in read(_AlphaTest=0.0, _AlphaRef=0.0)


def test_an_emitter_marked_to_fade_at_a_stop_says_over_how_many_frames():
    marked = lg_particles.emitter('made', block(ints=[(0x768, 30)], bytes_=[(0x755, 1)]))
    assert marked['fade_out'] == 30
    assert 'fade_out' not in lg_particles.emitter('made', block(ints=[(0x768, 30)]))
    waza = os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'particle', 'ew093')
    if not os.path.isdir(waza):
        pytest.skip('no Let\'s Go files here')
    def emitters(name):
        with open(os.path.join(waza, name), 'rb') as f:
            return {e['name']: e for e in lg_particles.read(f.read())}
    bending, hit = emitters('ew093_dist_hit01.ptcl'), emitters('ew093_hit.ptcl')
    assert (bending['dist_prim_sph01']['fade_out'], bending['dist_prim_ring01']['fade_out']) == (30, 30)
    assert 'fade_out' not in hit['flash_hit']


def test_a_picture_scale_of_nothing_by_nothing_is_no_scale_given(monkeypatch):
    """A component's first picture scale of 0 by 0 is taken as none given (1 by 1): read flat, the emitter would draw its picture's
    middle point alone, and a twin of a drawn ring would draw nothing (Disarming Voice). A scale on one axis only stays as it is said."""
    from types import SimpleNamespace
    import bdsp_unity

    def part(game_object, x, y):
        return {'m_GameObject': {'m_PathID': game_object}, '_UvRotation': [{'x': 0.0}], '_UvScale0': [{'x': x, 'y': y}]}

    trees = {'GameObject': {n: {'m_Name': 'e%d' % n} for n in (1, 2, 3)},
             'ParticleSystem': {20 + n: {'m_GameObject': {'m_PathID': n}} for n in (1, 2, 3)},
             'MonoBehaviour': {31: part(1, 0.0, 0.0), 32: part(2, 2.0, 1.0), 33: part(3, 0.0, 1.0)}}

    class Bundles:
        def __init__(self, data):
            pass

        def of_type(self, kind):
            return [SimpleNamespace(path_id=i, tree=t) for i, t in trees.get(kind, {}).items()]

        def typetree(self, o):
            return o.tree

    turned = {}
    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    monkeypatch.setattr(bd_particles, 'emitter', lambda name, t, *held: turned.setdefault(name, held[-1]) and {'name': name})
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])
    bd_particles.read(b'')
    assert turned == {'e1': (0.0, 1.0, 1.0), 'e2': (0.0, 2.0, 1.0), 'e3': (0.0, 0.0, 1.0)}


def test_a_standing_cards_turn_at_birth_by_chance_is_kept():
    from moves import lg_particles
    block = bytearray(0xac0)
    block[0x8aa] = 3
    struct.pack_into('<3f', block, 0x710, 0.0, 6.2832, 0.0)
    block[0x8b1] = 1            # that axis turns
    e = lg_particles.own_turn({'draw': 'own'}, bytes(block))
    assert e['turn3'][1] == [3.1416, 2.0], e     # (a full turn, lying either way)
    assert 'turn3' not in lg_particles.own_turn({'draw': 'upright'}, bytes(block))


def test_a_program_that_adds_its_points_colour_says_so():
    """SUPERPOWER's hoop (ew276 zimen): the fragment program ends by adding the point's own colour, orange and yellow, to its dark
    pictures. Multiplied by it, as every other mesh is, the hoop stood there as a dark blade."""
    from moves import lg_program
    vertex = 'MOV.F result.attrib[4], vertex.attrib[3];'
    fragment = 'ADD.F32 result_color0.xyz, R1, fragment.attrib[4];'
    assert lg_program.adds_points(vertex, fragment)
    assert not lg_program.adds_points(vertex, 'MUL.F32 result_color0.xyz, R1, fragment.attrib[4];')
    assert not lg_program.adds_points('MOV.F result.attrib[4], vertex.attrib[2];', fragment), 'another thing by point'
    assert not lg_program.adds_points(None, None)


def test_a_dissolve_is_written_with_its_keys_both_colours_and_both_alphas(monkeypatch):
    """`dissolve_tex01_col_multi` drawn by the game's own sum (FLAME WHEEL's wheel): both colours and both alphas as the file holds
    them, the keys (j, k, m) by the life's share, no particle colour and no wearing stand-in."""
    from moves import lg_particles, made
    def ramp_a(a):
        return {'maxColor': {'r': 0.29, 'g': 0.2, 'b': 0.14, 'a': a}, 'minMaxState': 0}
    colours = {'enabled': True, 'color0': ramp((1, 0, 0), (1, 0, 0)), 'color1': ramp_a(10.0)}
    words = {'_ColorTextureExpression': 1.0, '_keywords': {'_COMBINER_DISSOLVE_TEX01_COL_MULTI', '_COMBINERANIM0'}}
    keys = [(0.9, 1.84, 1.0, 0.0), (0.85, 0.42, 1.0, 1.0), (0.85, 0.42, 1.0, 1.0)]
    e = bd_particles.emitter('made', system(CustomDataModule=colours), {**words, '_dissolve_keys': keys})
    assert e['combine'] == 'dissolve' and e['dissolve'] == [[0.0, 0.9, 1.84, 1.0], [1.0, 0.85, 0.42, 1.0]]
    assert e['colour_2'][0][1:] == [0.29, 0.2, 0.14] and e['alpha_2'][0][1] == 10.0
    assert not {'alpha_erode', 'mix', 'tint'} & set(e) and 'combiner dissolve_tex01_col_multi' not in e.get('unread', ())
    assert made.lacks({'unread': [], 'steps': []}, {'f': [e]}, {}) == []
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'dissolve'})
    off = bd_particles.emitter('made', system(CustomDataModule=colours), {**words, '_dissolve_keys': keys})
    assert off['combine'] == 'picture' and off['alpha_erode'] == 1 and 'dissolve' not in off and 'colour_2' not in off


# The made-up dissolve move the player's test lays (`made_play.rs`, DISSOLVE_MOVE holds the same text).
DISSOLVE_PART = {
    "name": "made", "delay": 15, "duration": 30, "life": 12, "life_random": 0.5, "size": [120.0, 100.0, 80.0], "size_random": [0.0, 0.0, 0.0], "speed": 2.0,
    "follows": True, "count": 5.0, "every": 3, "blend": "over", "colour": [[0.0, 1, 0, 0], [1.0, 1, 0, 0]], "alpha": [[0.0, 1.0]], "combine": "dissolve",
    "combiner": "dissolve_tex01_col_multi", "colour_2": [[0.0, 0.29, 0.2, 0.14]], "alpha_2": [[0.0, 10.0]], "dissolve": [[0.0, 0.9, 1.84, 1.0], [1.0, 0.85, 0.42, 1.0]]}


def test_a_made_up_dissolve_is_written_as_the_player_reads_it():
    """BUG-c6de142b, end to end, the maker's half: the whole record of a dissolve part."""
    colours = {'enabled': True, 'color0': ramp((1, 0, 0), (1, 0, 0)), 'color1': {'maxColor': {'r': 0.29, 'g': 0.2, 'b': 0.14, 'a': 10.0}, 'minMaxState': 0}}
    words = {'_ColorTextureExpression': 1.0, '_keywords': {'_COMBINER_DISSOLVE_TEX01_COL_MULTI', '_COMBINERANIM0'}}
    keys = [(0.9, 1.84, 1.0, 0.0), (0.85, 0.42, 1.0, 1.0)]
    assert bd_particles.emitter('made', system(CustomDataModule=colours), {**words, '_dissolve_keys': keys}) == DISSOLVE_PART


def test_a_lines_length_centre_and_parts_are_read_from_their_own_words():
    """The stat rise's rings: the line's length is at 0x858 (130), its centre at 0x854 (-1) and its equal parts at 0x888 (15). The
    radius (354 along z) is not the line's."""
    e = lg_particles.emitter('made', block(floats=[(0x854, -1.0), (0x858, 130.0), (0x85c, 1.0), (0x860, 1.0), (0x864, 354.0)],
                                           ints=[(0x888, 15), (0x88c, 20)], bytes_=[(0x838, 13)]))
    assert e['shape'] == 'line_z'
    assert e['line'] == [130.0, -1.0]
    assert e['line_parts'] == 15


def test_a_line_bears_one_at_every_part_at_once_where_its_word_says_none_of_the_others():
    """SOLAR BEAM's sparks (BUG-5e1a7bf7, D-2342): 100 parts, the count 10, the word at 0x874 zero; ten were born in the first
    ten parts, out of the picture. One at each part; a count above 1 bears no more (not settled). The share at 0x88c is born less."""
    words = lambda word, less=0: block(floats=[(0x800, 10.0), (0x854, 0.0), (0x858, 800.0)], ints=[(0x888, 100), (0x874, word), (0x88c, less)], bytes_=[(0x838, 13)])
    every = lg_particles.emitter('made', words(0))
    assert (every['count'], every['line_parts'], every.get('parts_pick'), every.get('line_less')) == (100.0, 100, None, None)
    assert lg_particles.emitter('made', words(0, 50))['line_less'] == 0.5
    chance, turn = lg_particles.emitter('made', words(1, 50)), lg_particles.emitter('made', words(2))
    assert (chance['count'], chance['parts_pick']) == (10.0, 'chance') and 'line_less' not in chance
    assert (turn['count'], turn.get('parts_pick')) == (10.0, None)
    assert lg_particles.emitter('made', words(0), every=False)['count'] == 10.0, 'GUILLOTINE is left as it was'


def test_a_line_by_chance_says_no_parts():
    words = dict(floats=[(0x854, 0.0), (0x858, 50.0)], ints=[(0x888, 15)])
    chance = lg_particles.emitter('made', block(bytes_=[(0x838, 12)], **words))
    assert chance['line'] == [50.0, 0.0] and 'line_parts' not in chance
    other = lg_particles.emitter('made', block(bytes_=[(0x838, 7)], **words))
    assert 'line' not in other and 'line_parts' not in other


def test_the_stat_changes_rings_say_their_lines():
    waza = os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'particle')
    if not os.path.isdir(os.path.join(waza, 'es008')):
        pytest.skip('no Let\'s Go files here')

    def ring(move, name):
        with open(os.path.join(waza, move, name), 'rb') as f:
            return {e['name']: e for e in lg_particles.read(f.read())}['ring']

    up, down = ring('es008', 'es008_up.ptcl'), ring('es009', 'es009_down.ptcl')
    assert (up['line'], up['line_parts']) == ([130.0, -1.0], 15)
    assert (down['line'], down['line_parts']) == ([100.0, -1.0], 10)


def test_a_card_in_its_emitter_s_plane_holds_its_emitter_s_turn_once(monkeypatch):
    """A card kept in its emitter's own plane (stand byte 3) has that plane's turn (0x788) as `plane` alone: said again as the card's
    own turn at birth (`turn3`) it was laid twice, and the leaving ship's stern sheet stood upright (BUG-5e1a7bb5). The particle's own
    turn and the emitter's chance (0x794) stay in `turn3`; a mesh has no `plane` and keeps the sum."""
    monkeypatch.setattr(lg_particles, 'ON', frozenset(('own', 'stand')))
    turn = [(0x788, 0.6632), (0x78c, 1.5708), (0x708, 3.1416)]
    for world in (True, False):
        e = lg_particles.emitter('made', block(floats=turn, bytes_=[(0x8aa, 3)]))
        data = block(floats=turn, bytes_=[(0x8aa, 3)])
        made = lg_particles.stand(dict(e), data)
        lg_particles.plane(made, data)
        made = lg_particles.own_turn(made, data)
        assert made['plane'] == pytest.approx([0.6632, 1.5708, 0.0], abs=1e-4) and 'turn3' not in made, world
        assert made['rotation'] == pytest.approx(3.1416, abs=1e-4)
    swayed = block(floats=turn + [(0x794, 0.3)], bytes_=[(0x8aa, 3)])
    made = lg_particles.plane(lg_particles.emitter('made', swayed), swayed)
    assert lg_particles.own_turn(made, swayed)['turn3'] == [[0.3, 2.0], [0.0, 0.0], [0.0, 0.0]]
    assert made['plane'] == pytest.approx([0.6632, 1.5708, 0.0], abs=1e-4)
    meshed = lg_particles.own_turn({'mesh': {}}, block(floats=turn, bytes_=[(0x8aa, 3)]))
    assert meshed['turn3'][0] == [0.6632, 0.0] and meshed['turn3'][1] == [1.5708, 0.0] and 'plane' not in meshed


def test_a_further_picture_the_controller_does_not_scale_shows_once_on_the_card():
    """RAIN DANCE's splash (BUG-5e1a7c1b): the controller scales the first picture twice and not the mask, a strip of frames
    across that a quarter turn lays down the card's sheet. Joined first and scaled after, the mask's row was repeated into lines."""
    import math

    from PIL import Image, ImageDraw

    first = Image.new('RGBA', (32, 64), (255, 255, 255, 255))
    strip = Image.new('RGBA', (64, 16), (0, 0, 0, 0))
    for frame in range(4):
        ImageDraw.Draw(strip).rectangle((frame * 16 + 2, 2, frame * 16 + 3, 3), fill=(255, 255, 255, (frame + 1) * 60))
    out = bd_particles.laid_apart(first, [(strip, (1, 1), 0, 0)], [(math.pi / 2, 1.0, 1.0, (0, 0))], 2.0, 2.0, 1, 4, math.pi / 2)
    assert out.size == (16, 64)
    for row in range(4):
        cell = out.getchannel('A').crop((0, row * 16, 16, row * 16 + 16))
        lit = [v for v in cell.getdata() if v]
        assert lit == [(4 - row) * 60] * 4, (row, lit)      # one mark, the frames from the foot up


def test_a_further_picture_clamped_in_its_file_is_not_repeated_above_its_edge():
    """A further picture whose slot scales it above 1 on a clamped axis holds its edge there (BUG-5e1a7c1b's rule): it was laid as a
    repeated picture. A repeating axis repeats as before, and a quarter turn takes the clamped axis with it."""
    import math

    from PIL import Image

    def laid(wrap, turn=0.0, times=(2.0, 1.0)):
        layer = Image.new('RGBA', (4, 4), (255, 255, 255, 0))
        layer.putpixel((1, 1), (255, 255, 255, 255))
        first = Image.new('RGBA', (8, 8), (255, 255, 255, 255))
        return bd_particles.laid_apart(first, [(layer, (1, 1), 0, 0)], [(turn, *times, wrap)], 1.0, 1.0, 1, 1, 0.0).getchannel('A')

    lit = lambda a: sum(1 for v in a.getdata() if v > 200)
    repeated, held = laid((0, 0)), laid((1, 0))
    assert lit(held) * 2 == lit(repeated), (lit(held), lit(repeated))
    assert lit(laid((0, 1))) == lit(repeated)                                   # the clamped axis is not the one scaled
    assert lit(laid((0, 1), math.pi / 2)) * 2 == lit(laid((0, 0), math.pi / 2))     # turned, the clamped axis lies across


def test_a_solid_material_under_an_alpha_test_is_cut_by_it():
    """GIGA IMPACT's flying rocks (BUG-5e1a7c1d): blend one and zero, with the alpha test at a half. Drawn solid with no cut, each
    card showed its whole square, black where the particle's colour is black. An opaque material that asks no test stays whole."""
    def read(source, destination, **floats):
        return bd_particles.emitter('made', system(), material=dict(_SrcColor=source, _DestColor=destination, _BlendOpColor=0.0, **floats))
    for pair, word in (((1.0, 0.0), 'over'), ((1.0, 1.0), 'add'), ((1.0, 10.0), 'over')):
        cut = read(*pair, _AlphaTest=7.0, _AlphaRef=0.5)
        assert (cut['blend'], cut['alpha_ref']) == (word, 0.5), pair
    assert read(1.0, 0.0, _AlphaTest=7.0, _AlphaRef=0.5)['solid'] is True
    assert 'alpha_ref' not in read(1.0, 0.0, _AlphaTest=0.0, _AlphaRef=0.5)
    assert 'alpha_ref' not in read(1.0, 0.0, _AlphaTest=7.0, _AlphaRef=0.0)
    assert 'alpha_ref' not in read(5.0, 10.0, _AlphaTest=7.0, _AlphaRef=0.5)     # laid over by its own alpha: nothing to cut


@pytest.mark.skipif(not os.environ.get('FR3D_MADE_SET'), reason='a made set to look through is named by FR3D_MADE_SET')
def test_no_solid_card_of_the_made_set_shows_its_square():
    """Every card drawn solid (no ground, pillar or screen) is cut to nothing along its cells' rims (BUG-5e1a7c1d)."""
    import glob
    import json

    from PIL import Image
    folder = os.path.join(os.environ['FR3D_MADE_SET'], 'letsgo_effects')
    squares = {}
    for path in glob.glob(os.path.join(folder, 'made', '*.json')):
        with open(path, encoding='utf-8') as f:
            move = json.load(f)
        if move['move'].get('game') != 'bdsp':
            continue
        for stem, parts in move['files'].items():
            for e in parts:
                p = e.get('picture') or {}
                if not e.get('solid') or 'mesh' in e or e.get('draw') in ('flat', 'mesh', 'upright') or not p.get('file'):
                    continue
                alpha = Image.open(os.path.join(folder, p['file'])).convert('RGBA').getchannel('A')
                alpha = alpha.point(lambda v, ref=e.get('alpha_ref'): 255 if ref is None or v >= ref * 255 else 0)
                wide, high = alpha.width // p.get('across', 1), alpha.height // p.get('down', 1)
                rim = 0
                for row in range(p.get('down', 1)):
                    for col in range(p.get('across', 1)):
                        cell = alpha.crop((col * wide, row * high, (col + 1) * wide, (row + 1) * high))
                        edge = b''.join(cell.crop(box).tobytes() for box in
                                        ((0, 0, wide, 1), (0, high - 1, wide, high), (0, 0, 1, high), (wide - 1, 0, wide, high)))
                        rim = max(rim, sum(v > 0 for v in edge) / len(edge))
                if rim > 0.25:      # a quarter of a cell's rim left: its square shows
                    squares.setdefault('%s %s' % (stem, e.get('name')), []).append(os.path.basename(path)[:-5])
    assert not squares, squares


def part(keys, switch=1, loop=0, third=0):
    """An animation part's body: keys as (x, y, z, frame)."""
    return struct.pack('<4B2I', switch, loop, third, 0, len(keys), 0) + b''.join(struct.pack('<4f', *k) for k in keys)


def lg_file(*names, **how):
    path = os.path.join(game_files.named('FIRERED_LG_ROMFS'),
                        'bin', 'battle', 'waza', 'particle', *names)
    if not os.path.isfile(path):
        pytest.skip('no Let\'s Go files here')
    with open(path, 'rb') as f:
        return {e['name']: e for e in lg_particles.read(f.read(), **how)}


def test_an_emitters_own_size_keys_are_read():
    """SOLAR BEAM's rings at the foe: the emitter's size goes from 0.6 to 1.5 over the six frames it bears in (the EASL part)."""
    e = {}
    lg_particles.keyed(e, 'EASL', part([(0.6, 0.1, 0.6, 74), (1.5, 0.1, 1.5, 80)]), block())
    assert e['size_over'] == [[74.0, 0.6, 0.1, 0.6], [80.0, 1.5, 0.1, 1.5]]


def test_a_part_s_keys_are_read_whatever_its_third_byte():
    keys = [(1, 2, 3, 0), (4, 5, 6, 10)]
    one, other = lg_particles.keys_of(part(keys), 3), lg_particles.keys_of(part(keys, third=1), 3)
    assert one == other == [[0.0, 1.0, 2.0, 3.0], [10.0, 4.0, 5.0, 6.0]]
    assert lg_particles.keys_of(part(keys, loop=1), 3) == [] and lg_particles.keys_of(part(keys)[:-4], 3) == []


def test_dragon_pulses_rings_say_their_sizes():
    made = lg_file('ew406', 'ew406_at_st02_charge.ptcl')
    assert made['ring02_lo']['size_over'] == [[0.0, 20.0, 20.0, 20.0], [20.0, 60.0, 60.0, 60.0]]


def test_a_late_emitters_path_counts_from_the_effects_start():
    assert [k[0] for k in lg_file('ew063', 'ew063_beam.ptcl')['ring_smoke']['path']] == [-24.0, -4.0]
    beam = lg_file('ew060', 'ew060_at_beam.ptcl')
    assert [k[0] for k in beam['grain03_nor']['path']] == [-4.0, 12.0] and [k[0] for k in beam['top']['path']] == [0.0, 16.0]


def test_a_birth_shapes_scale_is_read():
    flat = block(floats=[(0x85c, 50), (0x860, 50), (0x864, 50), (0x868, 1.0), (0x86c, 0.2), (0x870, 1.0), (0x7a0, 1.0), (0x7a4, 1.0), (0x7a8, 1.0)])
    e = lg_particles.emitter('made', flat)
    lg_particles.scaled(e, flat)
    assert e['radius'] == [50.0, 10.0, 50.0] and 'scale_over' not in e
    e = lg_particles.emitter('made', flat)
    lg_particles.keyed(e, 'EASS', part([(2, 2, 2, 0), (12, 12, 12, 16)]), flat)
    lg_particles.scaled(e, flat)
    assert e['radius'] == [50.0, 50.0, 50.0] and e['radius_over'] == [[0.0, 2.0, 2.0, 2.0], [16.0, 12.0, 12.0, 12.0]]


def test_explosions_ground_ring_says_how_far_out_it_is_born():
    ring = lg_file('ew153', 'ew153_df_hit_under.ptcl')['hit_ring']
    assert ring['radius_over'] == [[0.0, 2.0, 2.0, 2.0], [30.0, 40.0, 40.0, 40.0], [60.0, 50.0, 50.0, 50.0]]


def test_an_emitters_own_scale_is_read():
    ten = block(floats=[(0x7a0, 10), (0x7a4, 10), (0x7a8, 10), (0x868, 1.0), (0x86c, 1.0), (0x870, 1.0)])
    e = lg_particles.emitter('made', ten)
    lg_particles.scaled(e, ten)
    assert e['scale_over'] == [[0.0, 10.0, 10.0, 10.0]]
    e = lg_particles.emitter('made', ten)
    lg_particles.keyed(e, 'EAES', part([(1, 1, 1, 0), (3, 3, 3, 10)]), ten)
    lg_particles.scaled(e, ten)
    assert e['scale_over'] == [[0.0, 1.0, 1.0, 1.0], [10.0, 3.0, 3.0, 3.0]]


def test_how_many_are_born_is_read_by_the_frame():
    e = {}
    lg_particles.keyed(e, 'EATR', part([(0, 0, 0, 0), (8, 0, 0, 12), (0, 0, 0, 48)]), block())
    assert e['count_over'] == [[0.0, 0.0], [12.0, 8.0], [48.0, 0.0]]


def test_an_emitters_own_alpha_and_colour_are_read():
    e = {}
    lg_particles.keyed(e, 'EAA0', part([(0, 1, 1, 6), (1, 1, 1, 30)]), block())
    lg_particles.keyed(e, 'EAC0', part([(0.05, 0.55, 0.87, 0), (1, 1, 1, 80)]), block())
    assert e['own_alpha'] == [[6.0, 0.0], [30.0, 1.0]]
    assert e['own_colour'] == [[0.0, 0.05, 0.55, 0.87], [80.0, 1.0, 1.0, 1.0]]


def test_speeds_falls_and_lives_are_read_by_the_frame():
    heavy = block(floats=[(0xb0, 0.0), (0xb4, -1.0), (0xb8, 0.0)])
    e = {}
    for tag, keys in (('EAOV', [(10, 0, 0, 0)]), ('EADV', [(3, 0, 0, 0), (1, 0, 0, 20)]), ('EAGV', [(0, 0, 0, 18), (0.08, 0, 0, 124)]),
                      ('EAPL', [(68, 0, 0, 0), (41, 0, 0, 54)])):
        lg_particles.keyed(e, tag, part(keys), heavy)
    assert e['out_over'] == [[0.0, 10.0]] and e['push_over'] == [[0.0, 3.0], [20.0, 1.0]]
    assert e['fall_over'] == [[18.0, 0.0, 0.0, 0.0], [124.0, 0.0, -0.08, 0.0]] and e['life_over'] == [[0.0, 68.0], [54.0, 41.0]]


def test_an_emitters_turn_keys_are_radians():
    e = {}
    lg_particles.keyed(e, 'EAER', part([(90, 0, 0, 0), (90, 0, 540, 180)]), block())
    assert e['tilt_over'] == [[0.0, 1.5708, 0.0, 0.0], [180.0, 1.5708, 0.0, 9.4248]]


def test_an_emitter_that_turns_by_the_frame_keeps_its_direction_and_no_turn_of_its_own():
    """MEGAHORN's horn: the keys say the emitter's turn, so the block's own is laid on nothing."""
    horn = lg_file('ew224', 'ew224_horn.ptcl')['horn']
    assert horn['tilt_over'][-1] == [52.0, 0.0, 0.0, 0.0] and 'tilt' not in horn and 'plane' not in horn and horn['tilt_frame']


def test_an_effect_of_the_world_keeps_none_of_the_lists():
    made = lg_file('ew153', 'ew153_df_hit_under.ptcl', world=True)
    assert made and not [k for e in made.values() for k in e if k.endswith('_over') or k.startswith('own_')]


def test_a_part_in_its_emitters_frame_says_so_where_the_emitter_turns():
    card, mesh = bytearray(block()), bytearray(block())
    card[0x8aa], mesh[0x8aa] = 3, 5
    turns = {'tilt_over': [[0.0, 0.0, 0.0, 0.0]]}
    assert lg_particles.framed(dict(turns), bytes(card))['tilt_frame'] and lg_particles.framed(dict(turns, mesh={}), bytes(mesh))['tilt_frame']
    assert 'tilt_frame' not in lg_particles.framed(dict(turns), bytes(mesh)) and 'tilt_frame' not in lg_particles.framed({}, bytes(card))


def test_a_child_keeps_none_of_the_lists():
    e = {'size_over': [[0, 1, 1, 1]], 'scale_over': [[0, 1, 1, 1]], 'own_alpha': [[0, 1]]}
    lg_particles.child(e, block(), 0, 10, [1.0, 1.0, 1.0])
    assert not {'size_over', 'scale_over', 'own_alpha'} & set(e)


def test_solar_beams_rings_at_the_foe_say_their_sizes():
    path = os.path.join(game_files.named('FIRERED_LG_ROMFS'),
                        'bin', 'battle', 'waza', 'particle', 'ew076', 'ew076_hitbeam.ptcl')
    if not os.path.isfile(path):
        pytest.skip('no Let\'s Go files here')
    with open(path, 'rb') as f:
        ring = {e['name']: e for e in lg_particles.read(f.read())}['ring']
    assert ring['size_over'] == [[74.0, 0.6, 0.1, 0.6], [80.0, 1.5, 0.1, 1.5]]


def test_a_strip_emitter_draws_no_card():
    """Its own program builds a strip from the strip's numbers (buf9) and has no corner of a card (BUG-5e1a7bf6: the zigzags in the air)."""
    trail = {'trail': {'life': 1.0}}
    made = dict(trail, draw='own')
    lg_particles.strip_alone(made, 'vec4 v = buf9[32];')
    assert made['draw'] == 'none' and made['trail']
    for held, vertex in ((dict(trail, draw='own'), 'vec4 v = buf6[32];'), (dict(trail, draw='own'), None), ({'draw': 'own'}, 'buf9[32]')):
        lg_particles.strip_alone(held, vertex)
        assert held['draw'] == 'own'


def test_a_half_turned_mesh_keeps_its_half_turn_and_its_chance():
    # BUG-5e1a7ba6: the stat fall's cones are born half turned about z and tipped by chance about x and y; the player reads a mesh's z turn
    # from `rotation` alone, and the chance was dropped where `turn3` was written already.
    block_ = block(floats=[(0x708, 3.1416), (0x710, 0.9532), (0x714, 6.2832)], bytes_=[(0x8aa, 3)])
    e = lg_particles.own_turn(lg_particles.half_turned({'rotation': 3.1416, 'mesh': {}, 'draw': 'own'}), block_)
    assert e['rotation'] == 3.1416
    assert e['turn3'] == [[0.4766, 2.0], [3.1416, 2.0], [3.1416, 0.0]]


def test_the_stat_falls_cones_stand_up():
    path = os.path.join(game_files.named('FIRERED_LG_ROMFS'),
                        'bin', 'battle', 'waza', 'particle', 'es009', 'es009_down.ptcl')
    if not os.path.isfile(path):
        pytest.skip("Let's Go's files are not here")
    with open(path, 'rb') as f:
        found = {e['name']: e for e in lg_particles.read(f.read(), spins=True, places=True, goes_on=True)}
    for name in ('down', 'down_add', 'glow'):
        assert found[name]['rotation'] == 3.1416, name
        # (their x and y are switched off, 0x8b0 and 0x8b1: the chance the block still holds for them is not taken, D-2127)
        assert found[name]['turn3'] == [[0.0, 0.0], [0.0, 0.0], [3.1416, 0.0]], name


# BUG-5e1a7c2f (FIRE SPIN's ring of fire): what an emitter's own program does stands over what its bytes say
_CUT = 'ADD.F32 R0.z, R1.x, fragment.attrib[0].w;\nMAD.F32.SAT R1.w, R0.z, {2, 0, 0, 0}.x, -{2, 0, 0, 0}.x;\n'
_PLAIN = 'MUL.F32 R1.x, fragment.attrib[0].w, R0.w;\nMAD.F32 R1.y, -R2.x, {2, 3, 0, 0}.x, {2, 3, 0, 0};\n'
_TWO = 'LDC.U64 D1.x, buf14[0];\nLDC.U64 D0.x, buf14[8];\n'


def _as_program(fragment):
    from moves import lg_particles, lg_program
    block = bytearray(lg_program.PROGRAM + 4)
    made = {'alpha_cut': True}
    lg_particles.as_program(made, bytes(block), [('', fragment)])
    return made


def test_an_alpha_is_cut_only_where_the_program_cuts_it():
    assert _as_program(_CUT + _TWO)['alpha_cut'] is True
    assert 'alpha_cut' not in _as_program(_PLAIN + _TWO)


def test_a_third_picture_is_worn_only_where_the_program_reads_one():
    assert _as_program(_CUT + _TWO)['no_third'] is True
    assert 'no_third' not in _as_program(_CUT + _TWO + 'LDC.U64 D0.x, buf14[16];\n')


# BUG-5e1a7c33 (PAY DAY's coins hang in the air): the pull turns with the emitter, and the ground the file says holds them
def test_a_pull_in_the_emitters_own_axes_turns_with_it_and_one_in_the_worlds_does_not():
    from moves import lg_particles
    block = bytearray(0x900)
    struct.pack_into('<3f', block, lg_particles.TURN, -math.pi / 2, 0.0, 0.0)
    of = lambda fall: lg_particles.turned({'direction': [0.0, 0.0, 1.0], 'fall': list(fall)}, bytes(block))
    coins = of((0.0, 0.0, -0.15))
    assert coins['direction'] == [0.0, 1.0, 0.0] and coins['fall'] == [0.0, -0.15, 0.0]      # up, and down again
    block[lg_particles.WORLD_PULL] = 1
    assert of((0.0, -0.01, 0.0))['fall'] == [0.0, -0.01, 0.0]                                  # said in the world's: as it stands


def test_a_mesh_unity_turns_to_its_flight_stands_along_it():
    # BUG-5e1a7c35: EARTH POWER's rocks stood all one way in a ring; in Brilliant Diamond they lean in over the foe
    from moves import bd_particles
    said = lambda mode, alignment: (lambda e: (bd_particles.renderer_said(e, {'m_RenderMode': mode, 'm_RenderAlignment': alignment}), e.get('stands'))[1])({'unread': set()})
    assert said(4, 4) == 'way' and said(4, 0) == 'view' and said(4, 2) is None


def test_a_ground_stop_is_read_whole():
    from moves import lg_particles
    said = lambda head, height, keep, hits, slide: lg_particles.collided({}, 'FCOL', bytes(head) + struct.pack('<ffif', height, keep, hits, slide))
    assert said((0, 1, 0, 0), 0.0, 1.0, 1, 1.0) == {'ground': {'at': 0.0, 'keep': 1.0, 'hits': 1, 'slide': 1.0, 'kind': 0, 'world': True}}   # PAY DAY
    assert said((1, 0, 0, 0), 21.0, 0.0, -1, 0.5) == {'ground': {'at': 21.0, 'keep': 0.0, 'hits': -1, 'slide': 0.5, 'kind': 1, 'world': False}}
    assert lg_particles.collided({}, 'CSDP', bytes(20)) == {}


def test_a_ball_in_parts_bears_the_count_alone_where_its_word_says_so():
    """BUG-5e1a7c59 (D-2342's word on a ball): WRAP's hit marks are born 3 and 2 a burst, each at a part by chance (word 1); one at
    each of 16 parts made five and eight times the sparks."""
    words = lambda word: block(floats=[(0x800, 3.0)], ints=[(0x874, word)], bytes_=[(0x838, 6), (0x83d, 16)])
    every, chance, turn = (lg_particles.emitter('made', words(w)) for w in (0, 1, 2))
    assert (every['count'], every['sphere_parts'], every.get('parts_pick')) == (16.0, 16, None)
    assert (chance['count'], chance['sphere_parts'], chance['parts_pick']) == (3.0, 16, 'chance')
    assert (turn['count'], turn['sphere_parts'], turn.get('parts_pick')) == (3.0, 16, None)


def test_a_ball_cut_by_a_table_bears_one_at_each_of_its_points():
    # EXPLOSION's rays (BUG-5e1a7c36): volume kind 5, tables 2, 2 and 3 are 4, 4 and 6 rays; ours bore one card for each emitter.
    for table, parts in ((0, 2), (2, 4), (3, 6), (4, 8), (5, 12), (6, 20), (7, 32)):
        e = lg_particles.emitter('line', block(floats=[(0x800, 1.0), (0x85c, 10.0), (0x860, 10.0), (0x864, 10.0)], bytes_=[(0x838, 5), (0x83c, table)]))
        assert (e['shape'], e['count'], e['sphere_parts'], len(e['points'])) == ('points', parts, parts, parts), table
        assert e['radius'] == [10.0, 10.0, 10.0]
        for x, y, z, *way in e['points']:
            assert abs(x * x + y * y + z * z - 1) < 1e-4 and way == [x, y, z]
        assert len({tuple(p) for p in e['points']}) == parts


def test_an_emitter_whose_blending_is_off_is_a_solid_thing_lying_over():
    """CELEBRATE's ground sheet, FISSURE's dome, stones, coins and horns: 0x898 is nothing, so the blend word beside it says nothing."""
    off = lg_particles.emitter('made', block(bytes_=[(0x898, 0), (0x89e, 1)]))
    assert (off.get('solid'), off['blend']) == (True, 'over')
    on = lg_particles.emitter('made', block(bytes_=[(0x89e, 1)]))
    assert 'solid' not in on and on['blend'] == 'add'
    stem = os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'particle', 'ew606')
    path = os.path.join(stem, 'ew606_bg_uplight.ptcl')
    if not os.path.isfile(path):
        pytest.skip('no Let\'s Go files here')
    with open(path, 'rb') as f:
        six = lg_particles.read(f.read())
    assert [(e['name'], e.get('solid', False)) for e in six] == [(e['name'], e['name'] == 'zimen_base02') for e in six]
    assert len(six) == 6 and any(e.get('solid') for e in six)


def dark_pulse(name):
    path = os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'particle', 'ew399', name)
    if not os.path.isfile(path):
        pytest.skip('no Let\'s Go files here')
    with open(path, 'rb') as f:
        return {e['name']: e for e in lg_particles.read(f.read())}


def test_a_block_that_does_not_blend_is_written_solid():
    """DARK PULSE's comb band is drawn solid by its file (blending off), cut at its test; the ground ring beside it blends."""
    under = dark_pulse('ew399_muzzle_under.ptcl')
    assert (under['Up_under_ring2_p'].get('solid'), under['Up_under_ring2_p']['alpha_test']) == (True, 0.5)
    assert 'solid' not in under['Up_under_ring_p']


def test_point_alpha_in_the_signed_form_is_read():
    """A mesh's point colours in the signed form (four signed bytes, 127 = one) were not read: the ground ring was drawn whole where
    the game shows only a band at a third of its width, fading at both rims."""
    under = dark_pulse('ew399_muzzle_under.ptcl')
    ring = under['Up_under_ring_p']['mesh']
    far = [math.hypot(p[0], p[2]) for p in ring['pos']]
    at = lambda radius: [a for r, a in zip(far, ring['alpha']) if abs(r - radius) < 2.0]
    assert max(at(47.8)) == 0 and max(at(94)) > 0.75 and max(at(162.1)) == 0      # (the points of a ring differ round it)
    assert 'alpha' not in under['Up_under_ring2_p']['mesh']


def test_an_emitter_not_drawn_is_made_undrawn():
    made = {'draw': 'own', 'trail': {'life': 1.0}}
    lg_particles.undrawn(made, block(bytes_=[(0x750, 0)]))
    assert made == {'draw': 'none'}
    held = {'draw': 'own', 'trail': {'life': 1.0}}
    lg_particles.undrawn(held, block())
    assert held == {'draw': 'own', 'trail': {'life': 1.0}}
    one, two = lg_particles.read(vfxb(block(ints=[(0x8b8, 20)]), block(ints=[(0x7f8, 60)], bytes_=[(0x750, 0)])))
    assert one.get('draw') != 'none' and two['draw'] == 'none'


def test_an_emitter_is_hidden_by_its_byte_not_its_name():
    data = vfxb(block(ints=[(0x8b8, 20)]), block(ints=[(0x7f8, 60)])).replace(b'trailing', b'guide_rn')
    out = lg_particles.read(data)
    assert [e['name'] for e in out] == ['guide_rn', 'trail'] and all(e.get('draw') != 'none' for e in out)


def test_an_undrawn_parent_still_bears_its_children():
    two = lg_particles.read(vfxb(block(ints=[(0x8b8, 20)], bytes_=[(0x750, 0)]), block(ints=[(0x7f8, 60)])))[1]
    assert two['born_of']['emitter'] == 0 and two.get('draw') != 'none'


def waza(folder, name):
    path = os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'particle', folder, name)
    if not os.path.isfile(path):
        pytest.skip('no Let\'s Go files here')
    with open(path, 'rb') as f:
        return {e['name']: e for e in lg_particles.read(f.read())}


def test_take_downs_first_aura_is_not_drawn():
    """BUG-5e1a7be6: ew036_bullet and ew036_bullet02 both hold the comet's two parts, alike but for the byte that says drawn: the move
    starts both at one place, so ours drew the comet twice and the first copy lived past the hit."""
    first, second = waza('ew036', 'ew036_bullet.ptcl'), waza('ew036', 'ew036_bullet02.ptcl')
    assert [first[n]['draw'] for n in ('aura_org', 'aura_main', 'ring_add')] == ['none'] * 3
    assert all(second[n].get('draw') != 'none' for n in ('aura_org', 'aura_main'))


def test_earthquakes_guide_is_still_not_drawn():
    assert waza('ew089', 'ew089_crack_kem01.ptcl')['pri_guid']['draw'] == 'none'


def test_pound_s_and_tackle_s_hit_flecks_square_their_colour():
    """BUG-5e1a7c3e: ew008_hit kona_plus02 reads another picture between the sample and the product."""
    path = os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'particle', 'ew008', 'ew008_hit.ptcl')
    if not os.path.isfile(path):
        pytest.skip('no Let\'s Go files here')
    with open(path, 'rb') as f:
        fleck = {e['name']: e for e in lg_particles.read(f.read())}['kona_plus02']
    assert fleck.get('squared') or 0 in fleck.get('colour_squared', []) or 0 in fleck.get('squared_slots', []), fleck


def test_blend_byte_three_multiplies_and_byte_four_lightens():
    """BUG-5e1a7c3f: the effect file's public layout names 3 multiply and 4 screen; BUBBLE BEAM's bubbles were laid as multiply."""
    words = {n: lg_particles.emitter('made', block(bytes_=[(0x89e, n)]))['blend'] for n in (3, 4)}
    assert words == {3: 'multiply', 4: 'screen'}


def real_emitters(move, name):
    waza = os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'particle', move)
    if not os.path.isdir(waza):
        pytest.skip('no Let\'s Go files here')
    with open(os.path.join(waza, name), 'rb') as f:
        return {e['name']: e for e in lg_particles.read(f.read())}


def test_psychics_taking_card_is_read_as_its_file_says():
    """PSYCHIC's violet is Let's Go's own card: it takes all the green and part of the blue from what stands behind (BUG-5e1a7be4).
    Its dark red on a foe's shaded side is that shade, not a misread card: the card stays as the file lays it (a guard)."""
    e = real_emitters('ew094', 'ew094_hit.ptcl')['ball_enb']
    assert e['blend'] == 'subtract' and e['mix']
    assert e['colour'] == [[0.0, 0.0, 1.0, 1.0]] and e['colour_2'] == [[0.0, 0.0, 1.0, 0.0]]
    assert e['alpha'] == [[0.0, 0.0], [0.36, 0.5], [0.39, 0.5], [1.0, 0.0]]
    assert e['shape'] == 'ball' and e['radius'] == [25.0, 25.0, 25.0] and e['arc'] == 3.1416 and e['arc_from'] == -1.5708
    path = os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'particle', 'ew094', 'ew094_hit.ptcl')
    with open(path, 'rb') as f:
        assert [x['soft'] for x in lg_particle.read(f.read())['emitters'] if x['name'] == 'ball_enb'] == [0.15]


def test_an_axis_switched_off_takes_no_turn():
    chance = [(0x710 + 4 * i, 6.2832) for i in range(3)]
    b = block(floats=chance, bytes_=[(0x8aa, 3), (0x8b0, 0), (0x8b1, 1), (0x8b2, 0)])
    e = lg_particles.emitter('made', b)
    e['mesh'] = {'pos': []}
    e = lg_particles.own_turn(e, b)
    assert e['turn3'] == [[0.0, 0.0], [3.1416, 2.0], [0.0, 0.0]] and 'turn_random' not in e


def test_a_spin_about_an_axis_switched_off_is_not_read():
    b = block(floats=[(0x720, -0.0873)], bytes_=[(0x8b0, 0), (0x8b1, 0), (0x8b2, 1)])
    assert 'spin_across' not in lg_particles.emitter('made', b)


def test_a_fixed_turn_on_an_axis_switched_off_is_not_read():
    b = block(floats=[(0x708, 3.1416)], bytes_=[(0x8b2, 0)])
    assert 'rotation' not in lg_particles.card_turn(lg_particles.emitter('made', b), b)


def test_digs_heap_turns_about_the_upright_alone():
    rock = real_emitters('ew091', 'ew091_rock_ground.ptcl')['rock1']
    assert rock['turn3'] == [[0.0, 0.0], [3.1416, 2.0], [0.0, 0.0]] and 'turn_random' not in rock


def test_growls_rings_do_not_tumble():
    ring = real_emitters('ew045', 'ew045_voice.ptcl')['ring_nor']
    assert 'spin_across' not in ring and ring['turn3'][0] == ring['turn3'][1] == [0.0, 0.0]


def test_pay_days_coins_still_tumble():
    coin = real_emitters('ew006', 'ew006_koban.ptcl')['koban']
    assert coin['spin_across'] == [[0.0873, 0.2792], [0.0873, 0.2792]] and coin['turn3'][1] == [3.1416, 2.0]


def test_hardens_star_keeps_its_eighth_turn():
    assert real_emitters('ew106', 'ew106_release.ptcl')['kirakira']['rotation'] == 0.7854


def test_psybeams_glow_keeps_its_quarter_turns():
    assert real_emitters('ew060', 'ew060_at_beam.ptcl')['glow']['turn3'] == [[1.5708, 0.0], [1.5708, 0.0], [0.0, 0.0]]


def test_superpowers_bands_lie_as_modelled_round_the_feet():
    """BUG-5e1a7bf6: the three zimen bands of ew276_muzzle_under switch every axis off and hold a full turn by chance in all three;
    taken, each band tumbled into a dark blade in the lawn, where Let's Go shows a ring round the user."""
    found = real_emitters('ew276', 'ew276_muzzle_under.ptcl')
    for name in ('zimen_Copy1', 'zimen_Copy1_Copy1', 'zimen_Copy1_Copy2'):
        assert 'turn_random' not in found[name] and not any(v for v, _ in found[name].get('turn3', [])), name


def test_a_picture_whose_size_switch_is_off_lies_once():
    """BUG-5e1a7bfe: numbers left over from a copied emitter, under three switches that are off."""
    floats = [(0x2e0, 4.0), (0x2e4, 2.0)]
    b = block(floats=floats)
    assert lg_particles._slide(b) == [] and lg_particles.places_of(b) is None
    b = block(floats=floats, bytes_=[(0xa53, 1)])
    assert lg_particles._slide(b)[0][:2] == [4.0, 2.0] and lg_particles.places_of(b)[0]['times'] == [4.0, 2.0]


def test_a_picture_whose_slide_switch_is_off_stands():
    floats = [(0x2c4, -0.01), (0x2cc, 0.25)]
    b = block(floats=floats)
    assert lg_particles._slide(b) == [] and lg_particles.places_of(b) is None
    b = block(floats=floats, bytes_=[(0xa51, 1)])
    assert lg_particles._slide(b)[0][2:] == [0.0, 0.01] and lg_particles.places_of(b)[0] == {'slide': [0.0, -0.01], 'at': [0.0, 0.25]}


def test_each_picture_goes_by_its_own_switches():
    b = block(floats=[(0x2e0, 4.0), (0x2e4, 2.0), (0x2c4, -0.01), (0x330, 3.0), (0x334, 1.0), (0x314, -0.02)], bytes_=[(0xa61, 1), (0xa63, 1)])
    slide = lg_particles._slide(b)
    assert [[round(v, 4) for v in row] for row in slide] == [[1.0, 1.0, 0.0, 0.0], [3.0, 1.0, 0.0, 0.02]]
    assert lg_particles.places_of(b)[0] == {} and lg_particles.places_of(b)[1]['times'] == [3.0, 1.0]


def test_a_picture_with_one_switch_on_is_read_as_before():
    b = block(floats=[(0x2e0, 4.0), (0x2e4, 2.0)], bytes_=[(0xa51, 1)])
    assert lg_particles._slide(b)[0][:2] == [4.0, 2.0] and lg_particles.places_of(b)[0]['times'] == [4.0, 2.0]


def test_dark_pulses_toothed_band_lays_its_comb_once_and_still():
    under = dark_pulse('ew399_muzzle_under.ptcl')
    rounded = lambda name: [[round(v, 4) for v in row] for row in under[name]['slide']]
    assert rounded('Up_under_ring2_p') == [[1, 1, 0, 0], [3, 1, 0, 0.02]]
    assert rounded('Up_under_ring_p')[0] == [4, 2, 0, 0.01]


def test_a_slide_its_program_never_loads_is_not_read():
    e = {'slide': [[2.0, 2.0, 0.0, 0.1], [1.0, 1.0, 0.0, 0.2]]}
    lg_particles.times_read(e, 'ADD buf6[736] buf6[816] buf6[784]')
    assert e['slide'] == [[2.0, 2.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.2]]


def test_hyper_beams_white_core_does_not_slide():
    core = real_emitters('ew063', 'ew063_beam.ptcl')['main_white_add']
    assert not core.get('slide') or core['slide'][0][2:] == [0.0, 0.0], core.get('slide')


def test_a_child_born_on_a_turning_meshs_points_turns_with_it():
    """SURF's spray (BUG-5e1a7c43) is born on the rolling crest's own vertices: the crest's turn keys are the spray's birth turn,
    its own 20 degrees added; a child born of anything else takes none."""
    crest = {'mesh': {}, 'tilt_frame': True, 'tilt_over': [[0.0, 1.2217, 0.0, 0.0], [220.0, 6.2832, 0.0, 0.0]]}
    spray = {'shape': 'points', 'tilt': [0.3491, 0.0, 0.0]}
    lg_particles.child(spray, block(), 0, 300, [1.0, 1.0, 1.0], crest)
    assert spray['tilt_over'] == [[0.0, 1.5708, 0.0, 0.0], [220.0, 6.6323, 0.0, 0.0]] and 'tilt_frame' not in spray
    for e, of in ((dict(shape='circle'), crest), (dict(shape='points'), {'mesh': {}, 'tilt_over': crest['tilt_over']}), (dict(shape='points'), None)):
        lg_particles.child(e, block(), 0, 300, [1.0, 1.0, 1.0], of)
        assert 'tilt_over' not in e, e


def test_a_strip_whose_program_lays_its_picture_across_says_so():
    """BUG-5e1a7bf6 (SUPERPOWER): an EP02 strip's own program takes the picture's across from the strip's side and its along from
    the place along the strip; laid the other way each lightning cell lay sideways, a black needle."""
    body = struct.pack('<8f', 0.0, 0.0, 0.0, 0.0, 0.0, 30.0, 0.0, 1.0) + bytes(16)
    made_up = with_part(vfxb(block(), block()), b'EP02', body)
    read = lg_particles.read(made_up)
    assert read[0].get('trail') and 'lay' not in read[0]['trail']
    across, along = 'SGT.F32 R1.x, vertex.attrib[0].w, {0, 0, 0, 0};\n', 'MOV.F R2.y, -vertex.attrib[1].w;\n'
    for text, want in ((across + along, 'across'), (across, None), (along, None), (None, None), ('', None)):
        e = {'trail': {'life': 1.0}}
        lg_particles.lies_across(e, text)
        assert e['trail'].get('lay') == want, text
    e = {}
    lg_particles.lies_across(e, across + along)
    assert e == {}


def test_superpower_s_and_karate_chop_s_strips_lie_along_their_pictures():
    """BUG-5e1a7bf6 on Let's Go's own files."""
    bolt = real_emitters('ew276', 'ew276_muzzle_under.ptcl')['Electric_Cylinder']
    assert bolt['trail'].get('lay') == 'across' and bolt['draw'] == 'none'
    chop = [e for f in ('ew002',) for name in sorted(os.listdir(os.path.join(game_files.named('FIRERED_LG_ROMFS'), 'bin', 'battle', 'waza', 'particle', f)))
            for e in real_emitters(f, name).values() if e['name'] == 'tail']
    assert chop and all(e['trail'].get('lay') == 'across' for e in chop)


def test_a_flicker_is_read_where_the_program_takes_it():
    """BUG-5e1a7bf6 (SUPERPOWER's chips stood whole): the emitter's own flicker of size and alpha."""
    words = dict(floats=[(0xe0, 0.8), (0xe8, 6.0), (0xf0, 1.0)])
    said = lambda *bytes_: block(bytes_=list(bytes_), **words)
    read = lg_particles.read(vfxb(said((0x9e5, 1), (0x9e7, 8)), block()))
    assert 'flicker' not in read[0], 'no program takes it'
    def held(b, text='LDB.F32 R0, buf6[224];'):
        e = {}
        lg_particles.flickers(e, b, text)
        return e.get('flicker')
    assert held(said((0x9e5, 1), (0x9e7, 8))) == {'depth': 0.8, 'cycle': 6.0, 'chance': 1.0, 'start': 0.0, 'wave': 'cosine', 'size': True}
    assert held(said((0x9e4, 1), (0x9e7, 16))) == {'depth': 0.8, 'cycle': 6.0, 'chance': 1.0, 'start': 0.0, 'wave': 'saw', 'alpha': True}
    assert held(said((0x9e4, 1), (0x9e5, 1), (0x9e7, 32)))['wave'] == 'square'
    assert held(said((0x9e5, 1), (0x9e6, 1), (0x9e7, 8))) is None, 'the second pair of numbers is not traced'
    assert held(said((0x9e5, 1), (0x9e7, 8)), 'ADD.F R0, R1, R2;') is None and held(said((0x9e5, 1), (0x9e7, 8)), None) is None
    assert held(block(bytes_=[(0x9e5, 1), (0x9e7, 8)])) is None, 'no cycle: nothing flickers'


def test_superpower_s_chips_flicker_and_its_bolt_takes_none():
    """BUG-5e1a7bf6 on Let's Go's own files."""
    held = real_emitters('ew276', 'ew276_muzzle_under.ptcl')
    assert held['tubu']['flicker']['size'] and held['tubu']['flicker']['depth'] == 0.8
    assert 'flicker' not in held['Electric_Cylinder']


def test_fire_spins_glow_is_one_to_a_band():
    """BUG-5e1a7c2f on Let's Go's own file."""
    held = real_emitters('ew083', 'ew083_fire_storm_p.ptcl')
    assert held['Emitter1']['duration'] == 2 and held['ring_wind']['duration'] == 42


def test_digs_heap_stands_in_equal_parts():
    """BUG-5e1a7c27 on Let's Go's own file."""
    held = real_emitters('ew091', 'ew091_in_ground.ptcl')
    assert held['rock_l_back2']['parts'] == 5 and held['rock_l_front2']['parts'] == 5


def test_the_ring_of_fire_spin_says_its_rim():
    """BUG-5e1a7c2f on Let's Go's own file."""
    held = real_emitters('ew083', 'ew083_fire_storm_p.ptcl')
    assert held['ring_wind']['lit_rim'] == [0.0, 1.0, 1.0, 2.5] and held['ring_wind']['combine'] == 'colour'
    assert 'lit_rim' not in held['Emitter1']


def test_a_flat_ring_mesh_that_stands_byte_0_faces_the_view():
    """BUG-5e1a7c8c: LEECH LIFE's broad ring stood on edge. The game's vertex program turns a byte-0 mesh's points by the view's
    billboard matrix (buf5[192..224]), as it turns a card's corners."""
    ring = lambda pos: {'mesh': {'pos': pos}, 'turn3': [[1.0, 0.5], [0.0, 0.0], [3.1416, 3.1416]]}
    standing = [[-1, -1, 0], [1, -1, 0], [0, 1, 0]]
    got = lg_particles.faces_eye(ring(standing), block(bytes_=[(0x8aa, 0)]))
    assert got['stands'] == 'view' and got['turn3'] == [[0.0, 0.0], [0.0, 0.0], [3.1416, 3.1416]], got
    for pos in ([[-1, 0, -1], [1, 0, -1], [0, 0, 1]], [[-1, -1, 0], [1, -1, 0.5], [0, 1, 0]]):
        assert 'stands' not in lg_particles.faces_eye(ring(pos), block(bytes_=[(0x8aa, 0)])), 'a mesh on the ground, or one with depth'
    assert 'stands' not in lg_particles.faces_eye(ring(standing), block(bytes_=[(0x8aa, 2)]))


def test_leech_lifes_broad_ring_faces_the_view():
    assert real_emitters('ew141', 'ew141_at_end_center.ptcl')['roll']['stands'] == 'view'


def test_a_part_born_by_its_way_says_how_many_it_has_room_for():
    """BUG-5e1a7caf (c): the word at 0x834 (LEECH SEED 3, QUIVER DANCE 5); what a full part does is a reading from a public copy of
    the library: the oldest ends and the new one is born (src/made_move.rs)."""
    e = lg_particles.emitter('made', block(bytes_=[(0x7f2, 1)], floats=[(0x824, 3.0)], ints=[(0x834, 3)]))
    assert e['room'] == 3
    assert 'room' not in lg_particles.emitter('made', block(bytes_=[(0x7f2, 1)], floats=[(0x824, 3.0)]))
    assert 'room' not in lg_particles.emitter('made', block(ints=[(0x834, 3)]))

