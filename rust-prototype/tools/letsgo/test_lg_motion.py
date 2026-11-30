"""D-310 E1: the eyes' and the gas's animated values the Pokemon import writes as data (lg_motion). The reading of the
blink is checked on a made-up state machine; the counts over the real packs (your own Let's Go files,
FIRERED_LETSGO_ROMFS; skipped without them) are the facts' (research/eye-motion-facts.md, design section 1).
Run: python -m pytest tools/letsgo/test_lg_motion.py (or run the file)."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lg_motion

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


def state(path, typ=0, clip=None, speed=0.0, transitions=(), states=()):
    s = dict(path=path, type=typ, transitions=list(transitions), states=list(states))
    if clip:
        s['motion'] = dict(clip=clip, speed=speed)
    return s


def tr(target, start=0.0, exit_time=None, conditions=()):
    return dict(target=target, exit_time_on=exit_time is not None, exit_time=exit_time or 1.0, blend=0.0, start=start,
                conditions=list(conditions))


def made_up_machine():
    T = 'Top/eye01_default'
    base = state(T + '/eye_base', states=[
        state(T + '/eye_base/eye01_default', transitions=[
            tr(T + '/eye_base/eye01_01', 0.0, conditions=[dict(parameter='eye01', test=1, value=1)]),
            tr(T + '/eye_base/eye01_03', 0.25, conditions=[dict(parameter='eye01', test=1, value=3)])]),
        state(T + '/eye_base/eye01_01', clip='eye01'), state(T + '/eye_base/eye01_03', clip='eye01')],
        transitions=[tr(T + '/eye_blink', conditions=[dict(parameter='to_Eye_blink', test=4, value=1)])])
    blink = state(T + '/eye_blink', states=[
        state(T + '/eye_blink/Entry', 1, transitions=[tr(T + '/eye_blink/eye01_01_start')]),
        state(T + '/eye_blink/eye01_01_start', clip='eye01', speed=1.0, transitions=[tr(T + '/eye_blink/eye01_03', 0.25, 0.01)]),
        state(T + '/eye_blink/eye01_03', clip='eye01', speed=1.0, transitions=[tr(T + '/eye_blink/eye01_01_end', 0.0, 0.275)]),
        state(T + '/eye_blink/eye01_01_end', clip='eye01', speed=1.0, transitions=[tr(T + '/eye_blink/Exit', 0.0, 0.01)]),
        state(T + '/eye_blink/Exit', 2)])
    return state('Top', 4, states=[state(T, states=[base, blink])])


def test_the_blink_is_read_from_the_machine_and_the_eye_clip():
    motion = dict(machines={'eye01': made_up_machine()},
                  eye_clip=dict(label='eye01', frames=81, fps=30,
                                mats={'EyeL': {'ColorUVTranslateV': (3, [(0, 0.0), (19, 0.0), (20, 0.5), (80, 0.5)])}}))
    b = lg_motion._blink(motion, ['EyeL'])
    assert [e['number'] for e in b['expressions']] == [1, 3]
    assert b['expressions'][1]['frame'] == 20.0 and b['expressions'][1]['values']['EyeL']['ColorUVTranslateV'] == 0.5
    assert [s['state'] for s in b['blink']] == ['eye01_01_start', 'eye01_03', 'eye01_01_end']
    assert b['blink'][1]['frames'] == [20.0, 22.0] and abs(b['blink'][1]['seconds'] - 2 / 30) < 1e-6
    assert b['blink'][1]['values']['EyeL']['ColorUVTranslateV'] == 0.5
    assert b['blink_trigger'] == 'to_Eye_blink'


def test_a_track_held_at_the_models_value_is_left_out():
    clip = dict(mats={'EyeL': {'ColorUVTranslateU': (1, [(0, 1.0)]), 'ColorUVTranslateV': (1, [(0, 0.5)]),
                               'Layer1UVTranslateU': (3, [(0, 1.0), (5, 1.02)])}})
    got = lg_motion._eye_tracks(clip, ['EyeL'], {'EyeL': {'ColorUVTranslateU': 1.0, 'ColorUVTranslateV': 0.0}})
    assert set(got['EyeL']) == {'ColorUVTranslateV', 'Layer1UVTranslateU'}


def _game_packs():
    import import_letsgo_pokemon as imp
    root = os.path.join(ROMFS, 'bin', 'archive', 'pokemon')
    for dex in range(1, 152):
        pack = os.path.join(root, 'pm%04d_00.gfpak' % dex)
        names, _ = imp.clip_names_for(pack)
        yield dex, pack, lg_motion.collect(pack, {g: n for g, n in names.items() if n})


def test_real_packs_blink_and_loop():
    if not ROMFS:
        return
    no_blink, loops = [], []
    for dex, pack, mo in _game_packs():
        if mo['eye_clip'] is None:
            no_blink.append(dex)
        if mo['loop_clip'] is not None:
            loops.append(dex)
    # Every kind in the game whose config has an eye layer names its eye01 clip; the configs without one are listed.
    assert no_blink == NO_EYE_LAYER, no_blink
    assert loops == LOOPS, loops


# Kinds in the game whose configs have no eye layer, so no blink (CATERPIE, BUTTERFREE, KAKUNA, BEEDRILL, ZUBAT,
# PARASECT, VENONAT, VENOMOTH, ABRA, STARYU, STARMIE, KABUTO), and those with a loop01 clip (the flames and the gas:
# CHARMANDER's line, BEEDRILL, PONYTA, RAPIDASH, GRIMER, MUK, GASTLY, KOFFING, WEEZING, HORSEA, MAGMAR, MOLTRES).
NO_EYE_LAYER = [10, 12, 14, 15, 41, 47, 48, 49, 63, 120, 121, 140]
LOOPS = [4, 5, 6, 15, 77, 78, 88, 89, 92, 109, 110, 116, 126, 146]


if __name__ == '__main__':
    for k, v in list(globals().items()):
        if k.startswith('test_'):
            v()
            print('ok', k)
