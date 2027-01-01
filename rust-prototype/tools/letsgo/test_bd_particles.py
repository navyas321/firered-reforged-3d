"""A field effect's part takes a colour picture: a flow map (`_n`) holds how the other pictures move, red and green only, and drawn as
the colour it makes a yellow sheet."""
import json
import math
import os
import zlib

import pytest

from moves import bd_particles, made


def _tree(*names):
    return dict(m_SavedProperties=dict(m_TexEnvs=[[slot, dict(m_Texture=dict(m_PathID=i + 1, name=name))] for i, (slot, name) in enumerate(names)]))


def test_a_flow_map_is_never_a_part_s_colour_picture():
    name = lambda env: env['m_Texture']['name']
    said = []
    tree = _tree(('_Texture0', 'fxpt_3_flow804_n'), ('_Texture1', 'fxpt_3_water01'))
    assert name(bd_particles.colour_env(tree, name, 'base', said.append)) == 'fxpt_3_water01' and not said
    tree = _tree(('_Texture1', 'fxpt_3_water01'), ('_Texture0', 'fxpt_3_water02'))
    assert name(bd_particles.colour_env(tree, name, 'base', said.append)) == 'fxpt_3_water02', 'its bound one, where that is a colour picture'
    assert bd_particles.colour_env(_tree(('_Texture0', 'fxpt_3_flow804_n')), name, 'wave', said.append) is None
    assert said == ['world: the fall part wave has a flow map alone: left out']


def _part(**over):
    from test_move_particles import system
    return bd_particles.emitter('made', system(), **over)


def test_an_emitter_says_its_renderers_order_number():
    """Unity draws the part with the lower number over (FLAME WHEEL's black band, -5, over its gold one)."""
    assert _part(renderer={'m_RenderMode': 0, 'm_SortingFudge': -5.0})['order'] == -5
    assert 'order' not in _part(renderer={'m_RenderMode': 0, 'm_SortingFudge': 0.0})


def _material(**colours):
    return {'m_SavedProperties': {'m_Floats': [['_DestColor', 10.0]],
                                  'm_Colors': [[k, dict(zip('rgba', v))] for k, v in colours.items()]}}


def test_a_picture_power_among_the_materials_colours_is_read():
    """The file keeps `_TexRgbPowRef` among the colours, its first number the one that counts."""
    e = _part(material=bd_particles.numbers_of(_material(_TexRgbPowRef=(2.0, 1.0, 1.0, 0.0))))
    assert e['picture_power'] == 2.0
    assert 'picture_power' not in _part(material=bd_particles.numbers_of(_material(_TexRgbPowRef=(1.0, 1.0, 1.0, 0.0))))


def test_a_scroll_among_the_materials_colours_is_said():
    assert 'picture scroll' in _part(material=bd_particles.numbers_of(_material(_UvScroll1=(0.5, 0.0, 0.0, 0.0))))['unread']


def test_a_mesh_particle_keeps_its_points_colours():
    pos, uv, tris = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)], [(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)], [(0, 1, 2)]
    # the sun's dome: white points, its rim's alpha nothing (Unity keeps them in bytes)
    mesh = bd_particles.mesh_of(pos, uv, tris, [(255, 255, 255, 0), (255, 255, 255, 255), (255, 0, 0, 51)])
    assert mesh['alpha'] == [0.0, 1.0, 0.2]
    assert mesh['colour'] == [[1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 0.0, 0.0]]
    # shares of one, as some files keep them
    assert bd_particles.mesh_of(pos, uv, tris, [(1.0, 1.0, 1.0, 0.5)] * 3)['alpha'] == [0.5] * 3
    # whole everywhere, or no colours at all: the made mesh says neither
    for none in ([(255, 255, 255, 255)] * 3, None, []):
        got = bd_particles.mesh_of(pos, uv, tris, none)
        assert 'alpha' not in got and 'colour' not in got


def test_a_renderer_says_how_its_mesh_stands():
    def said(**renderer):
        e = {'unread': set()}
        bd_particles.renderer_said(e, dict({'m_RenderMode': 4}, **renderer))
        return e.get('stands')

    assert said(m_RenderAlignment=0) == 'view'
    # in the world or by its own transform: as before. A billboard faces the view by itself.
    assert said(m_RenderAlignment=1) is None and said(m_RenderAlignment=2) is None and said() is None
    assert said(m_RenderMode=0, m_RenderAlignment=0) is None


def test_a_mesh_part_shaped_by_a_flow_map_or_a_mask_is_left_out_with_a_line(monkeypatch, capsys):
    """Such pictures only shape each other, and a mesh here is drawn with one: a mask drawn as the colour lays black teeth on the fall."""
    from types import SimpleNamespace
    import bdsp_unity
    go = lambda n: {'m_PathID': n}
    envs = [['_Texture%d' % i, dict(m_Texture=dict(m_PathID=i + 1, name=n))] for i, n in enumerate(('x_n', 'y_mask_01', 'z_m'))]
    obj = lambda i, tree: SimpleNamespace(path_id=i, tree=tree)
    held = {'GameObject': [obj(2, dict(m_Name='base')), obj(3, dict(m_Name='splash'))], 'Transform': [],
            'ParticleSystemRenderer': [obj(12, dict(m_GameObject=go(2), m_RenderMode=4, m_Materials=['worn'])), obj(13, dict(m_GameObject=go(3), m_RenderMode=0, m_Materials=[]))],
            'ParticleSystem': [obj(22, dict(m_GameObject=go(2))), obj(23, dict(m_GameObject=go(3)))]}
    worn = obj(30, dict(m_SavedProperties=dict(m_TexEnvs=envs)))

    class Bundles:
        def __init__(self, files):
            pass

        def of_type(self, kind):
            return held.get(kind, [])

        def typetree(self, o):
            return o.tree

        def ref(self, holder, pointer):
            return worn if pointer == 'worn' else SimpleNamespace(read=lambda: SimpleNamespace(m_Name=pointer['name']))

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    monkeypatch.setattr(bd_particles, 'emitter', lambda name, t, *rest: {'name': name})
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])
    assert [e['name'] for e in bd_particles.field(b'prefab')] == ['splash']
    assert capsys.readouterr().out == 'world: the fall part base is shaped by a flow map or a mask: left out\n'


def test_a_controller_s_two_lists_are_each_picture_s_start_and_its_rate():
    xyzw = lambda x=0.0, y=-0.0, z=0.0, w=-0.0: dict(x=x, y=y, z=z, w=w)
    controller = dict(_UvScale0=[xyzw(1.0, 1.0), xyzw(2.5, 2.0), xyzw(1.0, 1.0)], _UvScale1=[xyzw(), xyzw(), xyzw()],
                      _UvScroll0=[xyzw(), xyzw(0.0, 1.5, 1.0, -1.0), xyzw()], _UvScroll1=[xyzw(), xyzw(0.0, -3.0), xyzw()],
                      _UvRotation=[xyzw(), xyzw(1.57), xyzw()])
    first, second, third = bd_particles.places_of(controller)
    assert second == {'times': [2.5, 2.0], 'at': [0.0, -1.5], 'slide': [0.0, 3.0], 'chance': [1.0, 1.0], 'turn': [0.0, 1.57, 0.0]}
    assert first == {} and third == {}


def _pushed(monkeypatch, floats=(), mode=0):
    """`read` over one made-up pushed part of three pictures."""
    from types import SimpleNamespace
    import bdsp_unity
    from PIL import Image
    go = dict(m_PathID=2)
    xyzw = lambda x=0.0, y=0.0: dict(x=x, y=y, z=0.0, w=0.0)
    envs = [['_Texture%d' % i, dict(m_Texture=dict(m_PathID=i + 1, name=n), m_Scale=dict(x=1, y=1))] for i, n in enumerate(('flow_n', 'face', 'grain'))]
    keys = {'_DistortionAnim%d' % i: dict(r=t, g=v, b=0, a=0) for i, (t, v) in enumerate(((0, 0.5), (0.25, 0.5), (0.75, 1), (1, 1)))}
    numbers = dict(_Distortion=2, _DistortionStrengthX=0.2, _DistortionStrengthY=0.05, _MultiTextureMode=6, **dict(floats))
    obj = lambda i, tree: SimpleNamespace(path_id=i, tree=tree)
    held = {'GameObject': [obj(2, dict(m_Name='tail'))], 'Transform': [],
            'MonoBehaviour': [obj(5, dict(m_GameObject=go, _UvRotation=[xyzw()] * 3, _UvScale0=[xyzw(1, 1), xyzw(1, 3), xyzw(1, 1)],
                                          _UvScroll1=[xyzw(0, -3.0), xyzw(), xyzw()]))],
            'ParticleSystemRenderer': [obj(12, dict(m_GameObject=go, m_RenderMode=mode, m_Materials=['worn']))],
            'ParticleSystem': [obj(22, dict(m_GameObject=go))]}
    worn = obj(30, dict(m_SavedProperties=dict(m_TexEnvs=envs, m_Floats=numbers, m_Colors=list(keys.items()))))

    class Bundles:
        def __init__(self, files):
            pass

        def of_type(self, kind):
            return held.get(kind, [])

        def typetree(self, o):
            return o.tree

        def ref(self, holder, pointer):
            if pointer == 'worn':
                return worn
            return SimpleNamespace(read=lambda: SimpleNamespace(m_Name=pointer['name'], image=Image.new('RGBA', (4, 4)), m_ColorSpace=1))

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    monkeypatch.setattr(bd_particles, 'emitter', lambda name, t, *rest: {'name': name, 'unread': ['picture scroll']})
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])
    images = {}
    return bd_particles.read(b'prefab', images=images)[0], images


def test_a_pushed_part_names_its_seen_picture_its_map_and_its_strength(monkeypatch):
    part, images = _pushed(monkeypatch)
    assert (part['shift'], part['places_by_life']) == ([0.2, -0.05], True)
    assert part['bend_over'] == [[0, 0.5], [0.25, 0.5], [0.75, 1], [1, 1]]
    assert (part['texture'], part['map'], part['third'][0]) == ('face', ['flow_n-bend', True], 'grain')
    assert part['places'] == [{'times': [1.0, 3.0]}, {'slide': [0.0, 3.0]}, {}]
    assert 'unread' not in part and {'face', 'flow_n-bend', 'grain'} <= set(images)


def test_a_pushed_part_whose_second_picture_says_plus_is_pushed_all_the_same(monkeypatch):
    """GIGA IMPACT's rocks (BUG-5e1a7c1d): the second picture's blend word says how it joins the first, and a picture that only
    shifts is joined to nothing: the second is the part's picture, its thin lit edge with it."""
    part, images = _pushed(monkeypatch, floats={'_ColorTexture1BlendType': 1, '_AlphaTexture1BlendType': 1}.items())
    assert (part['texture'], part['map'], part['shift']) == ('face', ['flow_n-bend', True], [0.2, -0.05])
    assert 'flow_n' not in images


def test_a_trail_with_no_card_is_left_as_it_is(monkeypatch):
    part, _images = _pushed(monkeypatch, mode=5)
    assert 'shift' not in part and part['unread'] == ['picture scroll']


def test_the_ways_the_maker_lays_a_part_are_the_ones_the_player_s_made_up_diamond_move_plays():
    """The maker's half of made_play.rs `a_made_up_diamond_move_is_made_and_played_to_its_end`."""
    from moves import bd_particles
    assert {way for way, _ in bd_particles.BLENDS.values()} == {'add', 'over', 'subtract', 'multiply', 'screen', 'squared', 'reverse'}


def test_an_iced_mesh_keeps_the_second_colour_the_colour_word_takes_from_others():
    from moves import bd_particles
    both = {'colour_2': [[0.0, 0.39, 0.68, 1.0]], 'alpha_2': [[0.0, 0.0], [0.26, 0.68]]}
    e = {'combine': 'picture', 'ice': [1.0, 0.0, 2.0, 1.0], **both}
    bd_particles.words(e, {'_ColorTextureExpression': 0.0}, set())
    assert 'colour_2' not in e and 'alpha_2' not in e, 'the word takes them'
    bd_particles.iced(e, both)
    assert e['colour_2'] == both['colour_2'] and e['alpha_2'] == both['alpha_2']


def test_a_materials_unused_key_slots_are_no_keys():
    one = (1.0, 0.5, 1.0, 1.0)
    assert bd_particles.real_keys([one] + [(0.0, 0.0, 0.0, 0.0)] * 7) == [one]
    two = [(0.1, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.19)]
    assert bd_particles.real_keys(two + [(0.0, 0.0, 0.0, 0.0)] * 6) == two, "a later key has a time of its own"
    assert bd_particles.real_keys([(0.0, 0.0, 0.0, 0.0)] * 8) == [(0.0, 0.0, 0.0, 0.0)]
    floats = {'_keywords': {'_COMBINER_LIGHTPARAM01'}, '_dissolve_keys': bd_particles.real_keys([one] + [(0.0,) * 4] * 7)}
    e, unread = {'draw': 'mesh'}, {'combiner lightparam01'}
    bd_particles.light_bd(e, floats, unread, {'colour_2': [[0.0, 1.0, 1.0, 1.0]]})
    assert not unread and e['lit'] == [1.0, 0.5] and e['colour_2'], "one key over seven empty slots is a figure that stands: %r" % e


def test_a_light_key_that_settles_early_is_the_held_one():
    moved = [(0.1, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.16), (0.0, 0.0, 0.0, 1.0)]
    assert bd_particles.held_key(moved) == (0.0, 0.0)
    assert bd_particles.held_key([(1.0, 0.5, 0.0, 1.0)]) == (1.0, 0.5)
    assert bd_particles.held_key([(0.1, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.6)]) is None, "changing through the life is not one figure"
    e, unread = {'draw': 'mesh'}, {'combiner lightparam01'}
    bd_particles.light_bd(e, {'_keywords': {'_COMBINER_LIGHTPARAM01'}, '_dissolve_keys': moved}, unread, {})
    assert not unread and e['lit'] == [0.0, 0.0], e


def test_a_sheet_played_by_speed_or_by_one_row():
    curve = {'minMaxState': 1, 'scalar': 0.9999, 'maxCurve': {'m_Curve': [{'time': 0.0, 'value': 0.0}, {'time': 1.0, 'value': 1.0}]}}
    still = {'speed': 0.0, 'unread': set()}
    bd_particles.sheet_said(still, {'tilesX': 4, 'tilesY': 1, 'timeMode': 1, 'frameOverTime': curve}, None)
    assert not still['unread'] and (still['play'], still['first']) == ('held', 0), still
    moving = {'speed': 0.4, 'unread': set()}
    bd_particles.sheet_said(moving, {'tilesX': 4, 'tilesY': 1, 'timeMode': 1, 'frameOverTime': curve}, None)
    assert moving['unread'] == {'sheet time'}, "a particle that moves has a speed of its own"
    rows = {'speed': 0.4, 'unread': set()}
    bd_particles.sheet_said(rows, {'tilesX': 8, 'tilesY': 4, 'animationType': 1, 'frameOverTime': curve}, None)
    assert not rows['unread'] and rows['frames_at'][-1][1] < 8 / 32, "the sweep stays in the first row: %r" % rows


def test_a_part_of_one_and_zero_under_a_test_says_its_colour_goes_whole():
    """BUG-5e1a7c4e, GIGA IMPACT's `beam_core`: blend one and zero puts the colour down as it is; source alpha and zero puts it
    down times its alpha. The player cannot tell the two apart unless told."""
    from test_move_particles import system

    def read(source, **floats):
        return bd_particles.emitter('made', system(), material=dict(_SrcColor=source, _DestColor=0.0, _BlendOpColor=0.0, _AlphaTest=7.0, _AlphaRef=0.5, **floats))

    assert read(1.0).get('whole') is True and 'whole' not in read(5.0)
    assert {'whole', 'one_alpha'} <= made.DRAWN


def test_adding_by_the_backs_alpha_is_adding_over_a_solid_back():
    assert bd_particles.BLENDS[(1, 7, 0)] == bd_particles.BLENDS[(1, 1, 0)]


def test_a_cards_offset_toward_the_eye_is_turned_to_our_axis():
    """BUG-5e1a7cb8: Unity's card z looks away from the eye, ours at it. SPARK's hit (51.18 wide, offset -0.5) stands before BIDOOF
    and hides it in Diamond's film at 1161.90. A mesh's offset is not judged and stays; a card without an offset says none."""
    from test_move_particles import system

    def made_of(mode, z):
        return bd_particles.emitter('made', system(), renderer={'m_RenderMode': mode, 'm_Pivot': {'x': 0.1, 'y': 0.25, 'z': z}}).get('pivot')

    assert made_of(0, -0.5) == [0.1, 0.25, 0.5] and made_of(0, 1.5) == [0.1, 0.25, -1.5] and made_of(1, -0.5)[2] == 0.5
    assert made_of(4, -0.5) == [0.1, 0.25, -0.5]
    assert 'pivot' not in bd_particles.emitter('made', system(), renderer={'m_RenderMode': 0})


def test_a_card_its_file_turns_over_at_birth_hangs_the_other_way_from_its_pivot():
    """A half turn about x at birth turns a card over: its pivot's up is down (RETALIATE: the two black bars before the lens, one
    pivot, one turned over, close from the top and the bottom alike)."""
    from test_move_particles import system
    renderer = {'m_RenderMode': 0, 'm_Pivot': {'x': 0.0, 'y': 0.5, 'z': 0.0}}

    def pivot(x, three=True):
        t = system()
        t['InitialModule'] = dict(t['InitialModule'], rotation3D=three, startRotationX={'scalar': x, 'minScalar': x, 'minMaxState': 0})
        return bd_particles.emitter('made', t, renderer=renderer)['pivot']

    assert pivot(0.0) == [0.0, 0.5, 0.0]
    assert pivot(3.1415925) == [0.0, -0.5, 0.0] and pivot(-3.1415925) == [0.0, -0.5, 0.0]
    assert pivot(3.1415925, three=False) == [0.0, 0.5, 0.0], 'without the three axes the file means no turn about x'
    assert pivot(1.0) == [0.0, 0.5, 0.0], 'another turn is not read'


def test_a_card_aligned_to_its_emitter_or_its_flight_keeps_its_plane_and_its_turn_at_birth():
    """Unity's render alignment (`m_RenderAlignment`): 0 View and 3 Facing face the eye; 2 Local lies in the emitter's own plane,
    turned as the particle is born (a quarter about x lays a ring level); 4 Velocity takes its plane from the particle's flight."""
    import math
    from test_move_particles import system
    quarter = {'scalar': math.pi / 2, 'minScalar': math.pi / 2, 'minMaxState': 0}

    def card(alignment, mode=0):
        t = system()
        t['InitialModule'] = dict(t['InitialModule'], rotation3D=True, startRotationX=quarter,
                                  startRotationY={'scalar': 0.0, 'minScalar': 0.0, 'minMaxState': 0})
        return bd_particles.emitter('made', t, renderer={'m_RenderMode': mode, 'm_RenderAlignment': alignment})

    for faces in (0, 3):
        assert 'draw' not in card(faces) and 'turn3' not in card(faces)
    for alignment, draw in ((2, 'own'), (4, 'heading')):
        e = card(alignment)
        assert e['draw'] == draw and e['turn3'] == [[round(math.pi / 2, 4), 0.0], [0.0, 0.0], [0.0, 0.0]], e
    assert card(2, mode=1)['draw'] == 'stretched', 'only a card takes its plane from the alignment'
    # A transform that turns the emitter turns a card of its own plane with it: about x and y in the three, about z in its roll.
    half = math.sin(math.pi / 4)
    for q, turn3, roll in (((half, 0.0, 0.0, math.cos(math.pi / 4)), [round(math.pi, 4), 0.0], 0.0),
                           ((0.0, 0.0, half, math.cos(math.pi / 4)), [round(math.pi / 2, 4), 0.0], round(math.pi / 2, 4))):
        e = card(2)
        was = e.get('rotation', 0.0)
        bd_particles.stand(e, ((0.0, 0.0, 0.0), q, (1.0, 1.0, 1.0)))
        assert e['turn3'][0] == turn3 and round(e.get('rotation', 0.0) - was, 4) == roll, e


def test_a_quarter_turned_transform_leaves_nothing_about_y_and_z():
    """At a quarter about x the other two turns are one: said as a half each, a part born turned on top of it was turned wrong
    (the file's own quarter is a float a hair over, which gave the half turns)."""
    import math
    x = 0.7071068
    for sign in (1, -1):
        e = {'mesh': {}, 'turn3': [[1.0, 0.0], [0.0, 0.0], [0.0, 0.0]]}
        bd_particles.stand(e, ((0.0, 0.0, 0.0), (sign * x, 0.0, 0.0, x), (1.0, 1.0, 1.0)))
        assert e['turn3'] == [[round(1.0 + sign * math.pi / 2, 4), 0.0], [0.0, 0.0], [0.0, 0.0]] and e['tilt'][1:] == [0.0, 0.0], e


def test_a_rim_combiner_the_real_move_shows_no_rim_of_is_read_as_its_pictures_multiplied(monkeypatch):
    """BLAST BURN's smoke ring: `_COMBINER_FRESNEL_ONECOLOR_TEX2MULTIPLY`. The real move shows each puff one dark colour thinning at
    its soft edge and no other-coloured rim (a reading borne out by that one frame), so the combiner no longer holds its move; it is
    drawn as every combiner's stand-in, the first picture alone."""
    from moves import lg_particles
    floats = {'_keywords': {'_COMBINER_FRESNEL_ONECOLOR_TEX2MULTIPLY'}, '_MultiTextureMode': 6.0}
    assert bd_particles.unknown_keywords(floats['_keywords']) == set()
    assert bd_particles.combiner_of(floats) == 'fresnel_onecolor_tex2multiply'
    assert bd_particles.multiplied(floats) == []
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'rim_unseen'})
    assert bd_particles.unknown_keywords(floats['_keywords']) == {'combiner fresnel_onecolor_tex2multiply'}


def test_a_curve_runs_between_its_keys_by_their_slopes():
    """Unity's curve is smooth from key to key (Hermite), by each key's slopes; straight lines alone are slopes that say so."""
    key = lambda time, value, into=0.0, out=0.0: dict(time=time, value=value, inSlope=into, outSlope=out)
    curve = lambda *keys: bd_particles._curve(dict(scalar=2.0, maxCurve=dict(m_Curve=list(keys))))
    flat = curve(key(0.0, 0.0), key(1.0, 1.0))                          # flat at both ends: slow, fast, slow
    assert flat[0] == (0.0, 0.0) and flat[-1] == (1.0, 2.0) and (0.25, 0.3125) in flat, flat
    assert curve(key(0.0, 0.0, out=1.0), key(1.0, 1.0, into=1.0)) == [(0.0, 0.0), (1.0, 2.0)], 'a straight one needs no point between'
    step = curve(key(0.0, 0.0, out=float('inf')), key(1.0, 1.0))
    assert step == [(0.0, 0.0), (1.0, 0.0), (1.0, 2.0)], 'held until the next key'


def test_a_spin_taken_between_two_numbers_is_taken_by_chance():
    from test_move_particles import system
    t = system()
    t['RotationModule'] = dict(enabled=True, curve=dict(minMaxState=3, scalar=6.0, minScalar=-6.0))
    e = bd_particles.emitter('made', t)
    assert (e['spin'], e['spin_random']) == (0.0, 0.4)


def test_a_share_of_a_systems_particles_turns_the_other_way():
    from test_move_particles import system
    t = system()
    t['InitialModule']['randomizeRotationDirection'] = 0.5
    assert bd_particles.emitter('made', t)['spin_flip'] == 0.5
    assert 'spin_flip' not in bd_particles.emitter('made', system())


def test_a_size_that_changes_as_the_emitter_runs_is_kept_by_its_keys():
    from test_move_particles import system
    t = system()
    key = lambda time, value: dict(time=time, value=value, inSlope=1.0, outSlope=1.0)
    t['InitialModule']['startSize'] = dict(minMaxState=1, scalar=4.0, minScalar=4.0, maxCurve=dict(m_Curve=[key(0.0, 0.0), key(1.0, 1.0)]))
    e = bd_particles.emitter('made', t)
    assert e['size_birth'] == [(0.0, 0.0), (1.0, 1.0)] and e['size'][0] == bd_particles._n(4.0 * bd_particles.UNIT)
    assert 'start size curve' not in e.get('unread', ())


def test_a_speed_that_changes_over_a_life_is_kept_by_its_keys():
    from test_move_particles import system
    t = system()
    key = lambda time, value: dict(time=time, value=value, inSlope=-1.0, outSlope=-1.0)
    t['VelocityModule'] = dict(enabled=True, speedModifier=dict(minMaxState=1, scalar=2.0, minScalar=2.0, maxCurve=dict(m_Curve=[key(0.0, 1.0), key(1.0, 0.0)])))
    e = bd_particles.emitter('made', t)
    assert e['speed_over'] == [(0.0, 2.0), (1.0, 0.0)] and 'speed_share' not in e
    assert 'speed modifier' not in e.get('unread', ())


def _noise(**over):
    """A particle system whose noise module is on, as PRESENT's sparks' (a curve of the strength, one octave)."""
    curve = lambda top, keys=(): {'minMaxState': 1 if keys else 0, 'scalar': top, 'minScalar': top,
                                  'maxCurve': {'m_Curve': [{'time': t, 'value': v} for t, v in keys]}}
    noise = {'enabled': True, 'separateAxes': False, 'strength': curve(5.0, ((0.0, 0.1), (1.0, 0.01))),
             'strengthY': curve(0.0), 'strengthZ': curve(0.0), 'frequency': 5.0, 'scrollSpeed': curve(0.0), 'octaves': 1,
             'octaveMultiplier': 0.5, 'octaveScale': 2.0, 'damping': True, 'remapEnabled': False, 'positionAmount': curve(1.0)}
    noise.update(over)
    from test_move_particles import system
    return bd_particles.emitter('made', dict(system(), NoiseModule=noise))


def test_a_noise_module_s_figures_are_written_into_the_emitter():
    made = _noise()
    # strength 0.5 m/s at birth, 0.05 at the end of its life: units a frame (100 a metre, 30 frames a second); frequency per unit
    assert made['noise'] == {'over': [[0.0, 1.6667, 1.6667, 1.6667], [1.0, 0.1667, 0.1667, 0.1667]], 'frequency': 0.05}
    assert 'noise' not in made.get('unread', ())


def test_a_noise_module_s_own_axes_scroll_and_octaves_are_kept():
    curve = lambda v: {'minMaxState': 0, 'scalar': v, 'minScalar': v}
    made = _noise(separateAxes=True, strength=curve(0.3), strengthY=curve(0.6), strengthZ=curve(0.0), scrollSpeed=curve(3.0),
                  octaves=2, positionAmount=curve(0.5))
    assert made['noise'] == {'over': [[0.0, 0.5, 1.0, 0.0]], 'frequency': 0.05, 'scroll': 0.1, 'octaves': [2, 0.5, 2.0]}


def test_a_noise_module_of_no_strength_or_switched_off_writes_nothing():
    still = {'minMaxState': 0, 'scalar': 0.0, 'minScalar': 0.0}
    assert 'noise' not in _noise(strength=still)
    assert 'noise' not in _noise(enabled=False)


def test_a_noise_remap_is_said_and_its_field_still_drifts():
    made = _noise(remapEnabled=True)
    assert 'noise' in made and 'noise remap' in made.get('unread', ()) and not bd_particles.holds('noise remap')




@pytest.mark.parametrize('across,down,quarter', [(8, 1, 0.0), (1, 8, math.pi / 2)])
def test_a_dissolve_on_a_sheet_lays_no_picture_on_a_card_more_often_than_the_file(monkeypatch, across, down, quarter):
    """FLAME WHEEL's `fire_plus` and its copy (BUG-5e1a7c56): the first picture is a sheet of 8 cells and the material draws the others
    8 times across. The game lays the turn and that scale on the place in the whole sheet, the cell already in it, so a card holds
    each picture once: across the cells as they stand, or down them and turned a quarter. Read at the card's own place they were
    combed into stripes."""
    from types import SimpleNamespace
    import bdsp_unity
    from PIL import Image
    go = dict(m_PathID=2)
    xyzw = lambda x=0.0, y=0.0: dict(x=x, y=y, z=0.0, w=0.0)
    envs = [['_Texture%d' % i, dict(m_Texture=dict(m_PathID=i + 1, name=n), m_Scale=dict(x=8 if i else 1, y=1))] for i, n in enumerate(('water', 'cloud', 'flow'))]
    numbers = dict(_MultiTextureMode=6, _ColorTextureExpression=1)
    obj = lambda i, tree: SimpleNamespace(path_id=i, tree=tree)
    held = {'GameObject': [obj(2, dict(m_Name='fire_plus'))], 'Transform': [],
            'MonoBehaviour': [obj(5, dict(m_GameObject=go, _UvRotation=[xyzw(quarter)] * 3, _UvScale0=[xyzw(1, 1), xyzw(1, 1), xyzw(1, 1)]))],
            'ParticleSystemRenderer': [obj(12, dict(m_GameObject=go, m_RenderMode=0, m_Materials=['worn']))],
            'ParticleSystem': [obj(22, dict(m_GameObject=go, UVModule=dict(enabled=True, tilesX=across, tilesY=down)))]}
    worn = obj(30, dict(m_ValidKeywords=['_COMBINER_DISSOLVE_TEX01_COL_MULTI'], m_SavedProperties=dict(m_TexEnvs=envs, m_Floats=numbers, m_Colors=[])))

    class Bundles:
        def __init__(self, files):
            pass

        def of_type(self, kind):
            return held.get(kind, [])

        def typetree(self, o):
            return o.tree

        def ref(self, holder, pointer):
            if pointer == 'worn':
                return worn
            return SimpleNamespace(read=lambda: SimpleNamespace(m_Name=pointer['name'], image=Image.new('RGBA', (4, 4)), m_ColorSpace=1))

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    # (`sheet_said` on a stretched particle's grid of 1 by 8 over a picture 8 cells across: counted along its length, the card turned)
    swapped = dict(sheet=[8, 1], quarter=True, reversed=True) if quarter else dict(sheet=[across, down])
    monkeypatch.setattr(bd_particles, 'emitter', lambda name, t, *rest: {'name': name, 'combine': 'dissolve', **swapped})
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])
    images = {}
    part = bd_particles.read(b'prefab', images=images)[0]
    assert part['places_on_sheet'] is True
    # BUG-5e1a7cb0 (WHIRLPOOL's hit, bundles of thin lines): the file's turn is the sheet's already. The grid stays as the file
    # says it (swapped too, a card held a slice across all eight cells); the card still runs its across along its length, and
    # the cells are counted as the turn lands them, not from the far end a second time.
    assert part['sheet'] == [across, down] and 'reversed' not in part and bool(part.get('quarter')) == bool(quarter), part
    for k, name in ((1, 'cloud-read-st8,1,'), (2, 'flow-read-st8,1,')):
        assert (part['apart'] if k == 1 else part['further'])[0].startswith(name), part
        turn = part['places'][k].get('turn', [0.0, 0.0])[1]
        # how much of the sheet one card covers, turned as the player turns it, times the picture's eight across
        wide = abs(math.cos(turn)) / across + abs(math.sin(turn)) / down
        assert 8 * wide == pytest.approx(1.0, abs=1e-3), (k, turn)      # (the maker writes four places of the quarter)

def test_a_dissolve_names_its_three_pictures_each_at_its_place(monkeypatch):
    """`dissolve_tex01_col_multi` reads three pictures: the second's colours and the third's red as they are stored, each at its
    controller slot's place."""
    from types import SimpleNamespace
    import bdsp_unity
    from PIL import Image
    go = dict(m_PathID=2)
    xyzw = lambda x=0.0, y=0.0: dict(x=x, y=y, z=0.0, w=0.0)
    envs = [['_Texture%d' % i, dict(m_Texture=dict(m_PathID=i + 1, name=n), m_Scale=dict(x=1, y=1))] for i, n in enumerate(('water', 'cloud', 'flow'))]
    numbers = dict(_MultiTextureMode=6, _ColorTextureExpression=1)
    obj = lambda i, tree: SimpleNamespace(path_id=i, tree=tree)
    held = {'GameObject': [obj(2, dict(m_Name='fire_plus'))], 'Transform': [],
            'MonoBehaviour': [obj(5, dict(m_GameObject=go, _UvRotation=[xyzw()] * 3, _UvScale0=[xyzw(1, 1), xyzw(8, 1), xyzw(8, 1)],
                                          _UvScroll1=[xyzw(), xyzw(), xyzw(0, 1.0)]))],
            'ParticleSystemRenderer': [obj(12, dict(m_GameObject=go, m_RenderMode=0, m_Materials=['worn']))],
            'ParticleSystem': [obj(22, dict(m_GameObject=go))]}
    worn = obj(30, dict(m_ValidKeywords=['_COMBINER_DISSOLVE_TEX01_COL_MULTI'], m_SavedProperties=dict(m_TexEnvs=envs, m_Floats=numbers, m_Colors=[])))

    class Bundles:
        def __init__(self, files):
            pass

        def of_type(self, kind):
            return held.get(kind, [])

        def typetree(self, o):
            return o.tree

        def ref(self, holder, pointer):
            if pointer == 'worn':
                return worn
            return SimpleNamespace(read=lambda: SimpleNamespace(m_Name=pointer['name'], image=Image.new('RGBA', (4, 4)), m_ColorSpace=1))

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    monkeypatch.setattr(bd_particles, 'emitter', lambda name, t, *rest: {'name': name, 'combine': 'dissolve'})
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])
    images = {}
    part = bd_particles.read(b'prefab', images=images)[0]
    assert (part['apart'][0], part['further'][0]) == ('cloud-read', 'flow-read') and {'cloud-read', 'flow-read'} <= set(images)
    assert part['places'] == [{}, {'times': [8.0, 1.0]}, {'times': [8.0, 1.0], 'slide': [0.0, -1.0]}] and part['places_by_life'] is True
    assert len(part['wraps']) == 3


@pytest.mark.parametrize('bound', [(0, 2), (0,), (1, 2), ()])
def test_a_dissolving_part_with_a_picture_not_bound_reads_the_shaders_white(monkeypatch, bound):
    """BUG-5e1a7c4e: GIGA IMPACT, MOONLIGHT, WEATHER BALL and THROAT CHOP were dropped whole. `FxSystem/Particle` says `white` for
    each of `_Texture0` to `_Texture2` that its material leaves empty, so the part is drawn with white there."""
    from types import SimpleNamespace
    import bdsp_unity
    from PIL import Image
    go = dict(m_PathID=2)
    xyzw = lambda x=0.0, y=0.0: dict(x=x, y=y, z=0.0, w=0.0)
    envs = [['_Texture%d' % i, dict(m_Texture=dict(m_PathID=i + 1 if i in bound else 0, name=n), m_Scale=dict(x=1, y=1))]
            for i, n in enumerate(('water', 'cloud', 'flow'))]
    obj = lambda i, tree: SimpleNamespace(path_id=i, tree=tree)
    held = {'GameObject': [obj(2, dict(m_Name='disolv_ring'))], 'Transform': [],
            'MonoBehaviour': [obj(5, dict(m_GameObject=go, _UvRotation=[xyzw()] * 3, _UvScale0=[xyzw(1, 1)] * 3))],
            'ParticleSystemRenderer': [obj(12, dict(m_GameObject=go, m_RenderMode=0, m_Materials=['worn']))],
            'ParticleSystem': [obj(22, dict(m_GameObject=go))]}
    worn = obj(30, dict(m_ValidKeywords=['_COMBINER_DISSOLVE_TEX01_COL_MULTI'],
                        m_SavedProperties=dict(m_TexEnvs=envs, m_Floats=dict(_ColorTextureExpression=1), m_Colors=[])))

    class Bundles:
        def __init__(self, files):
            pass

        def of_type(self, kind):
            return held.get(kind, [])

        def typetree(self, o):
            return o.tree

        def ref(self, holder, pointer):
            if pointer == 'worn':
                return worn
            assert pointer['m_PathID'], 'an empty slot names nothing to read'
            return SimpleNamespace(read=lambda: SimpleNamespace(m_Name=pointer['name'], image=Image.new('RGBA', (4, 4)), m_ColorSpace=1))

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    monkeypatch.setattr(bd_particles, 'emitter', lambda name, t, *rest: {'name': name, 'combine': 'dissolve'})
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])
    images = {}
    part = bd_particles.read(b'prefab', images=images)[0]
    assert 'unread' not in part
    for slot, name in enumerate((part['texture'], part['apart'][0], part['further'][0])):
        if slot in bound:
            assert 'white' not in name
        else:
            assert images[name].convert('RGBA').getcolors() == [(images[name].width * images[name].height, (255, 255, 255, 255))]
    assert len(part['wraps']) == 3


@pytest.mark.skipif(not os.environ.get('FIRERED_BD_ROMFS'), reason='FIRERED_BD_ROMFS is not set')
def test_the_four_moves_whose_rings_leave_a_picture_unbound_are_made(tmp_path):
    """BUG-5e1a7c4e on Brilliant Diamond's own files: none of the four is left out."""
    made.make_bd_from(os.environ['FIRERED_BD_ROMFS'], str(tmp_path), moves=(416, 236, 311, 675))
    for number in (416, 236, 311, 675):
        with open(tmp_path / 'made' / ('%d.json' % number), encoding='utf-8') as f:
            held = json.load(f)
        assert not [e['name'] for emitters in held['files'].values() for e in emitters if 'dissolve' in ''.join(e.get('unread', ()))], number


def test_a_child_that_takes_its_parents_size_is_that_many_times_it():
    """BUG-5e1a7c55 (PERISH SONG): Unity multiplies the child's start size by the parent's, in metres."""
    parent = dict(name='note', size=[40.0, 40.0, 40.0])
    for inherit, want in ((['colour', 'size'], [20.0, 20.0, 20.0]), (['colour'], [50.0, 50.0, 50.0])):
        tree = dict(SubModule=dict(enabled=True, subEmitters=[dict(emitter=dict(m_PathID=2), type=0, properties=(1 if 'colour' in inherit else 0) | (2 if 'size' in inherit else 0))]))
        child = dict(name='chip', size=[50.0, 50.0, 50.0], count=1)
        bd_particles.children([(1, tree, dict(parent, count=1)), (2, {}, child)])
        assert child['size'] == want and child['born_of']['inherit'] == inherit, child


def _turning(**axes):
    from test_move_particles import constant, system
    t = system()
    t['RotationModule'] = dict(enabled=True, separateAxes=True, curve=constant(0.0), x=constant(0.0), y=constant(0.0), **{})
    t['RotationModule'].update(axes)
    return bd_particles.emitter('made', t)


def _by_curve(scalar, keys, low=None):
    curve = lambda ks: {'m_Curve': [{'time': t, 'value': v} for t, v in ks]}
    out = {'minMaxState': 2 if low else 1, 'scalar': scalar, 'minScalar': scalar, 'maxCurve': curve(keys)}
    if low:
        out['minCurve'] = curve(low)
    return out


def test_a_turn_over_life_by_a_curve_keeps_its_curve():
    """BUG-5e1a7c35 (EARTH POWER's slabs turned all their life): the file's curve stops them at a quarter of it."""
    e = _turning(x=_by_curve(1.74533, [(0, 1), (0.25, 0)]))
    assert e['spin_across'][0] == [0.0582, 0.0]
    x, y = e['spin_across_keys']
    assert x[0] == [0, 1] and x[-1] == [0.25, 0] and not y and 'spin_keys' not in e


def test_a_curve_that_is_nothing_turns_nothing():
    e = _turning(y=_by_curve(5.0, [(0, 0), (1, 0)]))
    assert 'spin_across' not in e and 'spin_across_keys' not in e


def test_a_curve_under_nothing_turns_the_other_way():
    e = _turning(curve=_by_curve(11.5, [(0, -1), (0.15, 0)]))
    assert e['spin'] == round(11.5 / 30, 4) and e['spin_keys'][0] == [0, -1]


def test_a_turn_between_two_curves_keeps_both():
    e = _turning(x=_by_curve(5.236, [(0, 1), (0.25, 0)], low=[(0, 0.5), (0.25, 0)]))
    assert e['spin_across_keys'][0] == [[0, 1], [0.25, 0]] and e['spin_across_keys_low'][0] == [[0, 0.5], [0.25, 0]]


def test_a_turn_by_one_number_or_between_two_is_as_today():
    for curve in ({'minMaxState': 0, 'scalar': 6.0, 'minScalar': 6.0}, {'minMaxState': 3, 'scalar': 6.0, 'minScalar': -6.0}):
        e = _turning(x=curve)
        assert 'spin_across_keys' not in e and 'spin_keys' not in e and e['spin_across'][0][0 if curve['minMaxState'] == 0 else 1] > 0


def test_the_turns_keys_are_drawn_words():
    words = {'spin_keys': [[0, 1]], 'spin_keys_low': [[0, 1]], 'spin_across_keys': [[[0, 1]], []], 'spin_across_keys_low': [[[0, 1]], []]}
    assert made.lacks({'steps': [{'do': 'particle', 'file': 'f'}], 'unread': []}, {'f': [words]}, {}) == []


def test_an_uneven_sphere_is_turned_as_its_shape_is():
    """BUG-5e1a7c55, PERISH SONG's notes: a sphere sized long in its own y and turned a quarter about x is long ahead, not up."""
    from test_move_particles import system

    def ball(scale, turn):
        t = system()
        t['ShapeModule'] = dict(enabled=True, type=0, radius={'value': 15.0}, radiusThickness=0.15, m_Scale=dict(zip('xyz', scale)), m_Rotation=dict(zip('xyz', turn)))
        return bd_particles.emitter('made', t)

    e = ball((0.06, 0.3, 0.06), (90.0, 0.0, 0.0))
    assert (e['shape'], e['radius'], e['tilt']) == ('sphere', [90.0, 450.0, 90.0], [1.5708, 0.0, 0.0])
    # (a sphere alike in every way is the same however it is turned)
    assert 'tilt' not in ball((1.0, 1.0, 1.0), (90.0, 0.0, 0.0)) and 'tilt' not in ball((0.06, 0.3, 0.06), (0.0, 0.0, 0.0))


def test_a_spheres_arc_is_said_to_run_about_its_own_z_and_a_clip_grown_one_keeps_its_turn():
    """BUG-5e1a7c55: the player takes Unity's arc about the shape's z (a reading); and PERISH SONG's sphere is sized by a clip, so
    it read 15 m every way when asked how even it is, and lost its quarter turn."""
    from test_move_particles import system
    turned = dict(x=90.0, y=0.0, z=0.0)

    def ball(arc):
        t = system()
        t['ShapeModule'] = dict(enabled=True, type=0, radius={'value': 15.0}, radiusThickness=0.15, m_Scale=dict(x=0.06, y=0.3, z=0.06), m_Rotation=turned, arc={'value': arc})
        return bd_particles.emitter('made', t)

    assert ball(180.0)['arc_z'] is True and 'arc_z' not in ball(360.0)
    shape = dict(type=0, m_Rotation=turned)
    grown = dict(x=[0.015, 0.06], y=[0.015, 0.3], z=[0.015, 0.06])
    e = {'shape': 'sphere', 'radius': [1500.0, 1500.0, 1500.0]}
    bd_particles.grow(e, grown, shape)
    assert e['tilt'] == [1.5708, 0.0, 0.0], e
    even = {'shape': 'sphere', 'radius': [1500.0, 1500.0, 1500.0]}
    bd_particles.grow(even, dict(x=[0.015, 0.06], y=[0.015, 0.06], z=[0.015, 0.06]), shape)
    assert 'tilt' not in even


def _circle(mode, bursts=(8,)):
    from test_move_particles import constant, system
    t = system()
    t['EmissionModule']['m_Bursts'] = [{'time': 0.1 * i, 'countCurve': constant(float(n)), 'cycleCount': 1, 'repeatInterval': 0.1} for i, n in enumerate(bursts)]
    t['ShapeModule'] = dict(enabled=True, type=10, radius={'value': 100.0}, arc={'value': 360.0, 'mode': mode}, m_Scale={'x': 1, 'y': 1, 'z': 1})
    return bd_particles.emitter('made', t)


def test_a_burst_spread_evenly_round_its_circle_says_its_parts():
    """BUG-5e1a7c35: Unity's arc mode 3 (BurstSpread) stands a burst's particles at equal steps."""
    assert _circle(3)['parts'] == 8 and _circle(3, (8, 8))['parts'] == 8
    assert 'parts' not in _circle(0) and 'parts' not in _circle(3, (1,))
    uneven = _circle(3, (8, 5))
    assert 'parts' not in uneven and 'arc spread' in uneven['unread']
    assert bd_particles.holds('arc spread') is False


@pytest.mark.skipif(not os.environ.get('FIRERED_BD_ROMFS'), reason='FIRERED_BD_ROMFS is not set')
def test_earth_powers_slabs_stand_evenly_and_stop_turning(tmp_path):
    """BUG-5e1a7c35 on Brilliant Diamond's own files: eight and sixteen slabs in equal parts, their turn ended at a quarter."""
    made.make_bd_from(os.environ['FIRERED_BD_ROMFS'], str(tmp_path), moves=(414,))
    with open(tmp_path / 'made' / '414.json', encoding='utf-8') as f:
        held = json.load(f)
    rows = {e['name']: e for emitters in held['files'].values() for e in emitters}
    assert (rows['gloundpillar']['parts'], rows['gloundpillar_Copy1']['parts']) == (8, 16)
    assert rows['gloundpillar']['spin_across_keys'][0][-1] == [0.25, 0.0]


def test_a_clamped_part_picture_holds_its_edge_and_is_not_repeated():
    from PIL import Image
    from moves import bd_particles
    picture = Image.new('RGBA', (4, 1), (255, 255, 255, 255))
    picture.putpixel((3, 0), (255, 255, 255, 0))
    clamped = bd_particles.part_picture(picture, 1.5, 1.0, 1, 1, 0.0, (1, 0))
    assert [clamped.getpixel((x, 0))[3] for x in range(6)] == [255, 255, 255, 0, 0, 0]
    repeated = bd_particles.part_picture(picture, 1.5, 1.0, 1, 1, 0.0, (0, 0))
    assert [repeated.getpixel((x, 0))[3] for x in range(6)] == [255, 255, 255, 0, 255, 255]


def _by_speed(**module):
    from test_move_particles import constant, system
    t = system()
    t['InitialModule'].update(startSize=constant(0.01), size3D=False)
    if module:
        t['SizeBySpeedModule'] = dict(dict(enabled=True, separateAxes=False, range=dict(x=0.0, y=1.0)), **module)
    return t


def _between(low, high):
    return dict(minMaxState=3, scalar=high, minScalar=low)


def test_the_size_by_speed_multiplies_the_size():
    """BUG-5e1a7c4e (GIGA IMPACT): Unity's SizeBySpeedModule, read nowhere, left the clouds a hundred times too small."""
    from test_move_particles import constant
    plain = bd_particles.emitter('made', _by_speed())['size']
    hundred = bd_particles.emitter('made', _by_speed(curve=_between(100.0, 100.0)))
    assert hundred['size'] == [v * 100 for v in plain] and 'size_by_speed' not in hundred
    assert bd_particles.emitter('made', _by_speed(curve=constant(100.0)))['size'] == hundred['size']
    assert bd_particles.emitter('made', _by_speed(enabled=False, curve=constant(100.0)))['size'] == plain
    axes = bd_particles.emitter('made', _by_speed(separateAxes=True, curve=constant(4.0), y=constant(1.0), z=constant(1.0)))
    assert axes['size'] == [plain[0] * 4, plain[1], plain[2]]
    two = bd_particles.emitter('made', _by_speed(curve=_between(1.0, 3.0)))
    assert two['size'] == [v * 3 for v in plain] and two['size_random'] == pytest.approx([2 / 3] * 3, abs=1e-3)


def test_a_child_takes_its_parents_size_by_speed():
    from test_move_particles import constant
    parent = bd_particles.emitter('cloud', _by_speed(curve=constant(100.0)))
    sizes = []
    for held in (parent, bd_particles.emitter('cloud', _by_speed())):
        tree = dict(SubModule=dict(enabled=True, subEmitters=[dict(emitter=dict(m_PathID=2), type=0, properties=2)]))
        child = dict(name='chip', size=[50.0, 50.0, 50.0], count=1)
        bd_particles.children([(1, tree, dict(held, count=1)), (2, {}, child)])
        sizes.append(child['size'][0])
    assert sizes[0] == pytest.approx(sizes[1] * 100, rel=1e-2)


def test_a_size_by_speed_curve_is_said_and_leaves_the_size():
    curve = _by_curve(1.0, [(0.0, 0.0), (1.0, 1.0)])
    e = bd_particles.emitter('made', _by_speed(curve=curve))
    assert e['size'] == bd_particles.emitter('made', _by_speed())['size']
    assert 'size by speed' in e['unread'] and 'size by speed' not in bd_particles.HOLDS
    assert [k[1] for k in e['size_by_speed']['keys']] == [0.0, 1.0]


def test_a_mesh_its_material_culls_the_front_of_shows_its_inside_alone():
    """BUG-5e1a7c4e: `opq_cly_prim`, a shell round the target once its size is read, is drawn from inside only (`_Cull` 1)."""
    from test_move_particles import system
    inside = lambda cull, mode: bd_particles.emitter('made', system(), material={'_Cull': cull}, renderer={'m_RenderMode': mode}).get('inside')
    assert inside(1, 4) is True
    assert inside(2, 4) is None and inside(0, 4) is None and inside(1, 0) is None


def _steered(monkeypatch, controller, mode=0, envs=('cloud', 'grain'), wraps=(0, 2), floats=(), pictures=None, system=()):
    """A made-up mesh-less part whose controller says `controller`'s lists, its material binding one picture per name of `envs`."""
    from types import SimpleNamespace
    import bdsp_unity
    from PIL import Image
    go = dict(m_PathID=2)
    slots = [['_Texture%d' % i, dict(m_Texture=dict(m_PathID=i + 1, name=n), m_Scale=dict(x=1, y=1))] for i, n in enumerate(envs)]
    obj = lambda i, tree: SimpleNamespace(path_id=i, tree=tree)
    held = {'GameObject': [obj(2, dict(m_Name='wall'))], 'Transform': [],
            'MonoBehaviour': [obj(5, dict(m_GameObject=go, **controller))],
            'ParticleSystemRenderer': [obj(12, dict(m_GameObject=go, m_RenderMode=mode, m_Materials=['worn']))],
            'ParticleSystem': [obj(22, dict(m_GameObject=go, **dict(system)))]}
    worn = obj(30, dict(m_SavedProperties=dict(m_TexEnvs=slots, m_Floats=dict(_MultiTextureMode=2 if len(envs) > 1 else 0, **dict(floats)), m_Colors=[])))
    pictures = pictures or {}

    class Bundles:
        def __init__(self, files):
            pass

        def of_type(self, kind):
            return held.get(kind, [])

        def typetree(self, o):
            return o.tree

        def ref(self, holder, pointer):
            if pointer == 'worn':
                return worn
            image = pictures.get(pointer['name'], Image.new('RGBA', (8, 8), (255, 255, 255, 255)))
            settings = SimpleNamespace(m_WrapU=wraps[0], m_WrapV=wraps[1])
            return SimpleNamespace(read=lambda: SimpleNamespace(m_Name=pointer['name'], image=image, m_ColorSpace=1, m_TextureSettings=settings))

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    monkeypatch.setattr(bd_particles, 'emitter', lambda name, t, *rest: {'name': name})
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])

    def system(stem, images):
        return bd_particles.read(b'prefab', images=images)

    images = {}
    return bd_particles.read(b'prefab', images=images), images, system


def _xyzw(x=0.0, y=0.0, z=0.0, w=0.0):
    return dict(x=x, y=y, z=z, w=w)


def _controller(times=(1.5, 1.0), start=(0.77, 0.0), slide=(-2.5, 0.0), second=None):
    second = second or (start, slide)
    return dict(_UvRotation=[_xyzw()] * 3, _UvScale0=[_xyzw(*times), _xyzw(*times), _xyzw(1, 1)],
                _UvScroll0=[_xyzw(*start), _xyzw(*second[0]), _xyzw()], _UvScroll1=[_xyzw(*slide), _xyzw(*second[1]), _xyzw()])


def test_a_part_s_picture_starts_and_slides_as_its_controller_says(monkeypatch):
    """BUG-5e1a7bea: RAPID SPIN's streaks are drawn as filled walls when the controller's start and slide are dropped."""
    parts, images, _system = _steered(monkeypatch, _controller(), envs=('cloud',))
    part = parts[0]
    assert part['places'][0] == {'times': [1.5, 1.0], 'at': [0.77, 0.0], 'slide': [-2.5, 0.0]}
    assert part['places_by_life'] is True and part['wraps'] == [['repeat', 'mirror']]
    assert '-part' not in part['texture'] and part['texture'] in images
    # A part whose slot says times alone is baked still, as before.
    still = _steered(monkeypatch, _controller(start=(0.0, 0.0), slide=(0.0, 0.0)), envs=('cloud',))[0][0]
    assert '-part1.5,1' in still['texture'] and 'places' not in still


def test_a_part_on_a_sheet_of_cells_slides_as_its_controller_says(monkeypatch):
    """The game's program lays the start, the slide, the times and the turn on the place in the whole sheet, the cell already in it."""
    sheet = dict(UVModule=dict(enabled=True, tilesX=1, tilesY=8, animationType=1, cycles=1.0))
    part = _steered(monkeypatch, _controller(), envs=('cloud',), system=sheet)[0][0]
    assert part['places'] == [{'times': [1.5, 1.0], 'at': [0.77, 0.0], 'slide': [-2.5, 0.0]}]
    assert part['places_on_sheet'] is True and 'picture scroll' not in part.get('unread', ())
    assert 'places_on_sheet' not in _steered(monkeypatch, _controller(), envs=('cloud',))[0][0]


def test_a_further_picture_rides_with_the_first_or_lies_apart(monkeypatch):
    from PIL import Image
    grain = Image.new('RGBA', (8, 8), (0, 0, 0, 0))
    grain.putpixel((0, 0), (255, 255, 255, 255))
    pictures = {'grain': grain}
    # The same slide, the second started a quarter down: one picture, the second shifted by that start.
    rides, images, _ = _steered(monkeypatch, _controller(start=(0.0, 0.0), second=((0.0, -0.25), (-2.5, 0.0))), pictures=pictures)
    part = rides[0]
    assert 'apart' not in part and len(part['places']) == 1 and len(part['wraps']) == 1
    joined = images[part['texture']]
    assert joined.getpixel((0, 2))[3] == 255 and joined.getpixel((0, 0))[3] == 0
    # Another slide: the second lies by itself.
    apart, images, _ = _steered(monkeypatch, _controller(second=((0.0, 0.0), (0.0, 1.0))), pictures=pictures)
    part = apart[0]
    assert part['apart'][0] in images and part['places'][1]['slide'] == [0.0, -1.0] and len(part['places']) == len(part['wraps']) == 2


def test_a_sliding_mesh_s_places_reach_the_written_move(monkeypatch, tmp_path):
    import json
    from moves import made
    _parts, _images, system = _steered(monkeypatch, _controller(), envs=('cloud',), mode=0)
    command = {'Macro': {'Name': 'ParticleCreate', 'Values': [{'Name': 'file', 'Values': ['a/wall.ptcl']}]},
               'IsActive': True, 'StartFrame': 2, 'EndFrame': 20, 'group': 1}
    assert made.make_bd(lambda n: [command], system, str(tmp_path), moves=(5,)) == [5]
    out = json.load(open(tmp_path / 'made' / '5.json'))['files']['wall.ptcl'][0]
    assert out['places'] == [{'times': [1.5, 1.0], 'at': [0.77, 0.0], 'slide': [-2.5, 0.0]}]
    assert out['places_by_life'] is True and out['picture']['wrap'] == [['repeat', 'mirror']] and '-part' not in out['picture']['file']


@pytest.mark.skipif(not os.environ.get('FIRERED_BD_ROMFS'), reason='FIRERED_BD_ROMFS is not set')
def test_rapid_spin_s_pictures_run(tmp_path):
    """BUG-5e1a7bea, on the game's own files: the streaks run, and no band ends in a drawn edge."""
    import json
    from PIL import Image
    from moves import made
    made.make_bd_from(os.environ['FIRERED_BD_ROMFS'], str(tmp_path), moves=(229,))
    with open(tmp_path / 'made' / '229.json', encoding='utf-8') as f:
        rows = {e['name']: e for e in json.load(f)['files']['ew229_spin.ptcl']}
    wrapped = lambda x, how: min(max(x, 0.0), 0.999999) if how == 'clamp' else x % 1 if how == 'repeat' else 1 - abs((x / 2 % 1) * 2 - 1)

    def drawn(name):
        """(share of the life, the mesh's point) -> its drawn alpha, the picture's times the point's own."""
        e = rows[name]
        place, wrap, mesh = e['places'][0], e['picture']['wrap'][0], e['mesh']
        image = Image.open(tmp_path / e['picture']['file']).convert('RGBA')
        times, at, slide = (place.get(k, plain) for k, plain in (('times', (1, 1)), ('at', (0, 0)), ('slide', (0, 0))))
        alpha = mesh.get('alpha') or [1.0] * len(mesh['uv'])
        points = []
        for tri in zip(*[iter(mesh['tris'])] * 3):
            for a in range(5):
                for b in range(5 - a):
                    parts = (a / 4, b / 4, (4 - a - b) / 4)
                    points.append(([sum(p * mesh['uv'][i][n] for p, i in zip(parts, tri)) for n in (0, 1)],
                                   sum(p * alpha[i] for p, i in zip(parts, tri))))

        def at_age(age, uv, own):
            x, y = (wrapped(uv[n] * times[n] + 0.5 - 0.5 * times[n] - (at[n] + slide[n] * age), wrap[n]) for n in (0, 1))
            return image.getpixel((int(x * image.width) % image.width, int(y * image.height) % image.height))[3] * own

        return points, at_age

    for name in ('up_wind', 'spinLine_prim', 'spin_prim1', 'spin_prim1_Copy1'):
        assert any(rows[name]['places'][0].get('slide', (0, 0))), name
        points, alpha = drawn(name)
        ends = (min(u for (u, _v), _a in points), max(u for (u, _v), _a in points))
        for step in range(rows[name]['life'] + 1):
            age = step / rows[name]['life']
            assert max(alpha(age, uv, own) for uv, own in points if any(abs(uv[0] - end) < 1e-6 for end in ends)) == 0, (name, step)
    points, alpha = drawn('up_wind')
    assert max(alpha(0.0, uv, own) for uv, own in points) == 0
    assert max(alpha(0.69, uv, own) for uv, own in points) > 250
    assert abs(abs(rows['spinLine_prim']['places'][0]['slide'][0]) / rows['spinLine_prim']['life'] - 0.1) < 1e-6


def test_a_world_part_takes_the_share_of_its_sets_speed_its_module_says():
    """BUG-5e1a7c56 (design/flame-wheel-middle-1231.md): FLAME WHEEL's clumps are born with the wheel's own speed."""
    from test_move_particles import constant, system
    def carry(share, space, on=True):
        module = {'enabled': on, 'm_Mode': 0, 'm_Curve': constant(share)}
        return bd_particles.emitter('made', dict(system(), moveWithTransform=space, InheritVelocityModule=module)).get('carry')
    assert [carry(1.0, 1), carry(0.2, 1), carry(-0.05, 1)] == [1.0, 0.2, -0.05]
    assert [carry(1.0, 0), carry(0.0, 1), carry(1.0, 1, on=False)] == [None, None, None], 'a part that goes with its set, no share, module off'


def _animated(monkeypatch, on=True, curves=None, shape=None, made=None):
    """`read` over one made-up emitter whose own object an Animator's clip lowers: y 0 at 0 and 0.5 s, -3 at 1 s."""
    from types import SimpleNamespace
    import bdsp_unity
    obj = lambda i, tree: SimpleNamespace(path_id=i, tree=tree)
    ptr = lambda i: dict(m_FileID=0, m_PathID=i)
    zero, one = dict(x=0.0, y=0.0, z=0.0, w=1.0), dict(x=1.0, y=1.0, z=1.0)
    place = lambda go, father, at: dict(m_GameObject=ptr(go), m_Father=ptr(father), m_LocalPosition=at, m_LocalRotation=zero, m_LocalScale=one)
    dense = dict(m_CurveCount=3, m_FrameCount=3, m_SampleRate=2.0, m_BeginTime=0.0, m_SampleArray=[0, 0, 0, 0, 0, 0, 0, -3, 0])
    clip = dict(m_Name='sink', m_SampleRate=60.0, m_ClipBindingConstant=dict(genericBindings=[dict(typeID=4, attribute=1, path=0)]),
                m_MuscleClip=dict(m_StartTime=0.0, m_StopTime=1.0, m_LoopTime=False, m_Clip=dict(data=dict(
                    m_StreamedClip=dict(curveCount=0, data=[]), m_DenseClip=dense, m_ConstantClip=dict(data=[])))))
    if curves:
        attributes, frames = curves
        dense = dict(m_CurveCount=len(attributes), m_FrameCount=len(frames), m_SampleRate=2.0, m_BeginTime=0.0, m_SampleArray=[v for f in frames for v in f])
        clip['m_ClipBindingConstant'] = dict(genericBindings=[dict(typeID=4, attribute=a, path=0) if isinstance(a, int)
                                                               else dict(typeID=198, attribute=zlib.crc32(a.encode()), path=0) for a in attributes])
        dense['m_CurveCount'] = len(frames[0])
        clip['m_MuscleClip']['m_Clip']['data']['m_DenseClip'] = dense
    held = {'GameObject': [obj(1, dict(m_Name='root', m_IsActive=True)), obj(2, dict(m_Name='pillar', m_IsActive=True))],
            'Transform': [obj(11, place(1, 0, dict(x=0.0, y=0.0, z=0.0))), obj(12, place(2, 11, dict(x=0.0, y=0.0, z=0.0)))],
            'Animator': [obj(20, dict(m_GameObject=ptr(2), m_Enabled=int(on), m_Controller=ptr(30)))],
            'MonoBehaviour': [], 'ParticleSystemRenderer': [], 'ParticleSystem': [obj(40, dict(m_GameObject=ptr(2), **({'ShapeModule': shape} if shape else {})))]}
    others = {30: obj(30, dict(m_AnimationClips=[ptr(31)])), 31: obj(31, clip)}

    class Bundles:
        def __init__(self, files):
            pass

        def of_type(self, kind):
            return held.get(kind, [])

        def typetree(self, o):
            return o.tree

        def ref(self, holder, pointer):
            return others.get(pointer['m_PathID'])

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    monkeypatch.setattr(bd_particles, 'emitter', made or (lambda name, t, *rest: {'name': name, 'delay': 2, 'path': [[0, 0.0, 5.0, 0.0]]}))
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])
    return bd_particles.read(b'prefab')[0]


def test_an_emitter_is_where_its_animator_s_clip_puts_it(monkeypatch):
    """BUG-5e1a7c35, EARTH POWER: Diamond sinks its slabs by an Animator on each emitter's object. A key a frame (30 a second), counted
    from the emitter's start (its delay, 2, taken off), in the move's centimetres over the part's own place."""
    path = {k[0]: k[1:] for k in _animated(monkeypatch)['path']}
    assert path[0] == [0.0, 5.0, 0.0] and path[13] == [0.0, 5.0, 0.0], 'frames 2 to 15: still'
    assert path[18] == [0.0, -95.0, 0.0] and path[28] == [0.0, -295.0, 0.0], (path[18], path[28])      # frames 20 and 30
    assert _animated(monkeypatch, on=False)['path'] == [[0, 0.0, 5.0, 0.0]]


def test_an_emitter_s_birth_shape_grows_as_its_animator_s_clip_says(monkeypatch):
    """BUG-5e1a7ca4: Diamond grows a birth shape by an Animator (PERISH SONG's among them). The shape's own size is read as one
    along each axis the clip moves, and `radius_over` (frames since the effect began) carries the clip's numbers."""
    shape = dict(enabled=True, type=0, radius=dict(value=2.0), m_Scale=dict(x=0.5, y=0.5, z=0.5))

    def made(name, t, *rest):
        s = t['ShapeModule']
        return {'name': name, 'shape': 'sphere', 'delay': 2, 'radius': [s['radius']['value'] * s['m_Scale'][a] for a in 'xyz']}

    grows = (['ShapeModule.m_Scale.%s' % a for a in 'xyz'], [(0.5, 0.5, 0.5), (0.5, 0.5, 0.5), (1.0, 3.0, 0.5)])
    e = _animated(monkeypatch, curves=grows, shape=shape, made=made)
    assert e['radius'] == [2.0, 2.0, 1.0]
    over = {k[0]: k[1:] for k in e['radius_over']}
    assert over[0] == over[15] == [0.5, 0.5, 1.0] and over[30] == [1.0, 3.0, 1.0], over
    wide = (['ShapeModule.radius.value'], [(2.0,), (2.0,), (6.0,)])
    e = _animated(monkeypatch, curves=wide, shape=shape, made=made)
    assert e['radius'] == [0.5, 0.5, 0.5] and e['radius_over'][30] == [30, 6.0, 6.0, 6.0]
    still = _animated(monkeypatch, on=False, curves=grows, shape=shape, made=made)
    assert still['radius'] == [1.0, 1.0, 1.0] and 'radius_over' not in still


def test_an_emitter_goes_turns_and_grows_as_its_animator_s_clip_says(monkeypatch):
    """BUG-5e1a7ca4, the rest of it: a clip moves a birth shape (SURF's kind), spins it (a circle about the upright), and turns or
    sizes the emitter's own object."""
    at = dict(x=0.0, y=0.0, z=0.0)
    shape = dict(enabled=True, type=10, radius=dict(value=1.0), m_Scale=dict(x=1.0, y=1.0, z=1.0), m_Position=at, m_Rotation=dict(x=90.0, y=0.0, z=0.0))
    made = lambda name, t, *rest: {'name': name, 'shape': 'circle', 'delay': 2, 'radius': [100.0] * 3, 'size': [10.0] * 3, 'path': [[0, 0.0, 5.0, 0.0]]}
    three = lambda name: ['%s.%s' % (name, a) for a in 'xyz']

    e = _animated(monkeypatch, curves=(three('ShapeModule.m_Position'), [(0, 0, 0), (0, 0, 0), (0, 0, 1.5)]), shape=shape, made=made)
    path = {k[0]: k[1:] for k in e['path']}      # (counted from the emitter's start, its delay taken off)
    assert path[0] == [0.0, 5.0, 0.0] and path[28] == [0.0, 5.0, 150.0], (path[0], path[28])

    spin = (three('ShapeModule.m_Rotation'), [(90, 0, 0), (90, 0, 0), (90, 180, 0)])
    e = _animated(monkeypatch, curves=spin, shape=shape, made=made)
    assert {k[0]: k[1:] for k in e['tilt_over']}[30] == [0.0, -3.1416, 0.0] and 'path' in e

    e = _animated(monkeypatch, curves=([4], [(0, 0, 0), (0, 0, 0), (0, 180, 0)]), shape=shape, made=made)
    assert e['tilt_over'][30] == [30, 0.0, -3.1416, 0.0]
    three_axes = _animated(monkeypatch, curves=([4], [(-45, 90, 0), (-45, 90, 0), (-45, 90, 36)]), shape=shape, made=made)
    assert 'tilt_over' not in three_axes, 'a turn about more than one axis is read for a mesh alone'
    mesh = lambda name, t, *rest: dict(made(name, t), draw='mesh', mesh={'pos': []})
    hand = _animated(monkeypatch, curves=([4], [(-45, 90, 0), (-45, 90, 0), (-45, 90, 36)]), shape=shape, made=mesh)
    assert hand['tilt_over'][30] == [30, -0.7854, -1.5708, -0.6283] and hand['tilt_frame']

    e = _animated(monkeypatch, curves=([3], [(1, 1, 1), (1, 1, 1), (3, 3, 3)]), shape=shape, made=made)
    assert e['size_over'][30] == [30, 30.0, 30.0, 30.0] and e['radius_over'][30] == [30, 3.0, 3.0, 3.0]


@pytest.mark.skipif(not os.environ.get('FIRERED_BD_ROMFS'), reason='FIRERED_BD_ROMFS is not set')
def test_earth_powers_slabs_sink_by_diamonds_own_clip(tmp_path):
    """BUG-5e1a7c35 on Brilliant Diamond's own files: still to frame 14 of the set, then down; keyed at the frame less the delay, 1."""
    made.make_bd_from(os.environ['FIRERED_BD_ROMFS'], str(tmp_path), moves=(414,))
    with open(tmp_path / 'made' / '414.json', encoding='utf-8') as f:
        held = json.load(f)
    rows = {e['name']: e for emitters in held['files'].values() for e in emitters}
    for name in ('gloundpillar', 'gloundpillar_Copy1'):
        path = {k[0]: k[1:] for k in rows[name]['path']}
        rest = rows[name]['path'][0][2]
        got = [round(path[f - rows[name]['delay']][1] - rest, 1) for f in (14, 24, 32, 36, 40, 44)]
        assert all(abs(a - b) <= 0.5 for a, b in zip(got, (0, -7.4, -30.7, -50.4, -76.7, -110.3))), (name, rows[name]['delay'], got)


def test_a_bursts_interval_keeps_its_fraction():
    """BUG-5e1a7c56 (design/flame-wheel-middle-1231.md): 0.05 s is 1.5 frames; said as 2, a quarter of FLAME WHEEL's clumps were
    never born, and nine streams of 0.3 were one burst."""
    from test_move_particles import constant, system

    def every(seconds, cycles=0):
        burst = {'time': 0.0, 'countCurve': constant(3.0), 'repeatInterval': seconds, 'cycleCount': cycles}
        return bd_particles.emitter('made', dict(system(), EmissionModule={'enabled': True, 'rateOverTime': constant(0.0), 'm_Bursts': [burst]}))['every']
    assert [every(0.05), every(0.01), every(0.1), every(0.05, cycles=1)] == [1.5, 0.3, 3, 0]
