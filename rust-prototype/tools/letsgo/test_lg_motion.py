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


MODELS = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), 'assets', 'models')
GAS = ('gastly', 'koffing', 'weezing')
FLAMES = ('charmander', 'charmeleon', 'charizard', 'ponyta', 'rapidash', 'magmar', 'moltres')


def _glb(key):
    import json, struct
    p = os.path.join(MODELS, key, key + '.glb')
    if not os.path.exists(p):
        return None
    d = open(p, 'rb').read()
    return json.loads(d[20:20 + struct.unpack_from('<I', d, 12)[0]])


def test_imported_gas_and_flames_name_what_the_game_reads():
    """The game draws the gas from the mask material and moves it by the loop: the mask material says its fill material
    and where the model rests, and the loop holds a track set for both; a flame's material has its loop tracks (skipped
    without an import)."""
    for key in GAS:
        j = _glb(key)
        if j is None:
            return
        loop = j['scenes'][0]['extras']['lg_motion']['loop']
        gas = [m for m in j['materials'] if (m.get('extras') or {}).get('lg', {}).get('kind') == 10]
        assert gas, key
        for m in gas:
            lg = m['extras']['lg']
            assert lg['fill'] in loop['materials'] and m['name'] in loop['materials'], (key, m['name'], lg.get('fill'))
            assert 'transU' in loop['materials'][m['name']] and len(lg['mask_rest']) == 2 and len(lg['scroll']) == 8
    for key in FLAMES:
        j = _glb(key)
        if j is None:
            return
        loop = j['scenes'][0]['extras']['lg_motion']['loop']
        fire = [m['name'] for m in j['materials'] if (m.get('extras') or {}).get('lg', {}).get('kind') == 9]
        assert fire and all(n in loop['materials'] for n in fire), (key, fire)


# The rule (ruled 2026-11-30): a clip layer drives only what the pack's own config mask lists for that layer. Over the 151
# kinds, the tracks that MOVE in a layer's clip and that the layer's mask does not list; the three gas kinds' own counts.
UNLISTED_TOTAL = {('eye01', 'values'): 2, ('eye01', 'bones'): 3, ('eye01', 'visibility'): 0,
                  ('loop01', 'values'): 0, ('loop01', 'bones'): 0, ('loop01', 'visibility'): 6}
UNLISTED_GAS = {92: 0, 109: 0, 110: 6}   # GASTLY, KOFFING, WEEZING: moving visibility tracks in loop01 the mask does not list


def test_tracks_a_layers_mask_does_not_list_are_counted_not_applied():
    if not ROMFS:
        return
    total, gas = {}, {}
    for dex, pack, mo in _game_packs():
        for layer, c in lg_motion.unlisted_tracks(mo).items():
            for k, v in c.items():
                total[(layer, k)] = total.get((layer, k), 0) + v
            if dex in UNLISTED_GAS:
                gas[dex] = gas.get(dex, 0) + c['visibility'] + c['values'] + c['bones']
    print('unlisted tracks over the 151 kinds:', total, 'gas kinds:', gas)
    assert total == UNLISTED_TOTAL, total
    assert gas == UNLISTED_GAS, gas


if __name__ == '__main__':
    for k, v in list(globals().items()):
        if k.startswith('test_'):
            v()
            print('ok', k)
