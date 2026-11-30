"""FT-8: the import works out, from each kind's idle clip, the moment at which the face joint (the head; the waist where
a kind has no head joint) is closest to its rest direction; the portrait holds that moment. A Pokemon-only rule (MR-8):
a person's model gets no moment and its import is unchanged. The checks over the real packs need your own Let's Go files
(FIRERED_LETSGO_ROMFS) and are skipped without them.
Run: python -m pytest tools/letsgo/test_portrait_moment.py (or run the file)."""
import math, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import char2glb

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')
I = (0.0, 0.0, 0.0, 1.0)


def pitch_quat(deg):
    """A turn of `deg` about x (the face nods)."""
    h = math.radians(deg) / 2
    return (math.sin(h), 0.0, 0.0, math.cos(h))


def skeleton(names):
    bones = [dict(name=n, parent=-1 if i == 0 else 0) for i, n in enumerate(names)]
    bind = [((0.0, float(i), 0.0), I, (1.0, 1.0, 1.0)) for i in range(len(names))]
    return bones, bind


def idle(joint, degrees, fps=30):
    return dict(frames=len(degrees), fps=fps, bones={joint: dict(trans=[], rot=[(f, pitch_quat(d)) for f, d in enumerate(degrees)], scale=[])})


def test_the_moment_is_where_the_head_is_closest_to_its_rest_direction():
    bones, bind = skeleton(['Origin', 'Waist', 'Head'])
    r = char2glb.most_level_moment(bones, bind, idle('Head', [-36, -20, -4, 10, 25, 3, -30]))
    assert r['joint'] == 'Head' and r['joint_kind'] == 'head'
    assert r['t'] == round(5 / 30, 4), r
    assert abs(abs(r['pitch']) - 3) < 0.01 and abs(abs(r['pitch_t0']) - 36) < 0.01, r


def test_the_earliest_of_equal_moments_and_the_first_frame_when_already_level():
    bones, bind = skeleton(['Origin', 'Head'])
    assert char2glb.most_level_moment(bones, bind, idle('Head', [10, 5, -5, 5]))['t'] == round(1 / 30, 4)
    assert char2glb.most_level_moment(bones, bind, idle('Head', [0, 12, -12]))['t'] == 0.0


def test_a_face_that_does_not_turn_keeps_the_first_frame():
    bones, bind = skeleton(['Origin', 'Head'])
    assert char2glb.most_level_moment(bones, bind, idle('Head', [20.0, 20.1, 20.2, 20.1]))['t'] == 0.0


def test_the_face_joint_is_the_head_else_the_waist_else_the_root():
    assert char2glb.face_joint(skeleton(['Origin', 'Waist', 'Head'])[0]) == (2, 'head')
    assert char2glb.face_joint(skeleton(['Origin', 'Waist', 'HeadA', 'EffHeadCenter01', 'pm_HeadSkin'])[0]) == (2, 'head')
    assert char2glb.face_joint(skeleton(['Origin', 'Waist', 'EffHeadCenter01'])[0]) == (1, 'waist')
    assert char2glb.face_joint(skeleton(['Origin', 'Spine'])[0]) == (0, 'root')
    # a kind without a head nods with its waist
    bones, bind = skeleton(['Origin', 'Waist'])
    assert char2glb.most_level_moment(bones, bind, idle('Waist', [15, 1, 9]))['t'] == round(1 / 30, 4)


def test_only_a_pokemon_model_gets_a_moment():
    bones, bind = skeleton(['Origin', 'Head'])
    clip = idle('Head', [30, 0, 30])
    person = dict(materials=[dict(shader='CharaDefaultShader'), dict(shader='CharaEyeShader')])
    pokemon = dict(materials=[dict(shader='PokeDefaultShader')])
    assert char2glb.portrait_moment(person, bones, bind, clip) is None
    assert char2glb.portrait_moment(pokemon, bones, bind, clip)['t'] == round(1 / 30, 4)


def test_every_real_pack():
    """Over the real packs: every Pokemon's moment lies inside its idle and is at least as level as the first frame; no
    person's pack gets one."""
    if not ROMFS or not os.path.isdir(ROMFS):
        try:
            import pytest
            pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        except ImportError:
            print('skipped: FIRERED_LETSGO_ROMFS is not set')
            return
    import import_letsgo_pokemon, import_letsgo_trainers
    from test_eyes import normal_model
    wrong = []
    folder = os.path.join(ROMFS, 'bin', 'archive', 'pokemon')
    for dex in range(1, 152):
        pack = os.path.join(folder, 'pm%04d_00.gfpak' % dex)
        a = import_letsgo_pokemon.clips_for(pack)['Idle']
        if a is None:
            continue
        m = normal_model(pack)
        bind = [(tuple(b['trans']), tuple(char2glb.quat_xyz(*b['rot'])), tuple(b['scale'])) for b in m['bones']]
        r = char2glb.portrait_moment(m, m['bones'], bind, a)
        if r is None or not (0 <= r['t'] <= (a['frames'] - 1) / float(a['fps']) + 1e-6) or abs(r['pitch']) > abs(r['pitch_t0']) + 1e-6:
            wrong.append('pm%04d %s' % (dex, r))
    # Every person's and thing's pack the people table names (as test_model_rules.py lists them).
    import json
    tr = import_letsgo_trainers
    packs = sorted({row['pack'] for row in tr.wanted(json.load(open(tr.TABLE, encoding='utf8'))).values() if row.get('pack')})
    assert packs, 'the people table names no pack'
    for pack in packs:
        path = os.path.join(ROMFS, 'bin', 'archive', 'chara', 'data', 'ob' if pack.startswith('ob') else 'tr', pack + '.gfpak')
        if not os.path.exists(path):
            continue
        m = normal_model(path)
        if char2glb.portrait_moment(m, m['bones'], [], dict(frames=1, fps=30, bones={})) is not None:
            wrong.append(pack + ' (not a Pokemon) got a portrait moment')
    assert not wrong, '\n'.join(wrong)


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')
