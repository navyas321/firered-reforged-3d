"""The block `lg_faces` (lg_motion), on made-up packs and materials with PIKACHU's numbers. Run: python -m pytest tools/letsgo/test_lg_faces.py"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import eye_steps
import import_letsgo_pokemon as ip
import lg_motion

U, V = 'ColorUVTranslateU', 'ColorUVTranslateV'


def material(name, translate=(1.0, 0.0), scale=(2.0, 1.0)):
    return dict(name=name, values=dict(ColorUVScaleU=scale[0], ColorUVScaleV=scale[1], ColorUVTranslateU=translate[0], ColorUVTranslateV=translate[1]))


def fixed(value):
    return (1, [(0, value)])


def keyed(*keys):
    return (3, list(keys))


def clip(frames=21, **mats):
    return dict(frames=frames, fps=30, mats=mats)


# PIKACHU's hit: the eye's V stepped down through three cells and back, twelve keys; the mouth opens from frame 4.
HURT = clip(EyeL={U: fixed(1.0), V: keyed((0, 0.75), (1, 0.75), (10, 0.75), (15, 0.5), (16, 0.5), (17, 0.25), (18, 0.25), (19, 0.25), (20, 0.0))},
            Mouth={U: keyed((0, 1.0), (4, 0.5)), V: fixed(0.0)})
MASKS = {'Base': {'EyeL': [U, V], 'Mouth': [U, V]}, 'eye01': {'EyeL': [U, V]}, 'mouth01': {'Mouth': [U, V]}}


def motion(layers=MASKS, **more):
    return dict(layers=layers, machines=more.get('machines', {}), tables=more.get('tables', {}))


def block(clips, materials=None, **more):
    return lg_motion.faces(materials or [material('EyeL'), material('Mouth')], motion(**more), clips, True)


def test_a_clip_s_track_is_written_as_the_cells_it_steps_through():
    got, report = block({'Hurt': HURT})
    hurt = got['clips']['Hurt']
    assert (hurt['frames'], hurt['fps']) == (21, 30)
    assert hurt['tracks']['EyeL'] == [[0, 0.0, -0.75], [15, 0.0, -0.5], [17, 0.0, -0.25], [20, 0.0, 0.0]]
    assert hurt['tracks']['Mouth'] == [[0, 0.0, 0.0], [4, -1.0, 0.0]]
    assert got['version'] == 1 and got['parts']['EyeL'] == dict(rest=[1.0, 0.0], scale=[2.0, 1.0])
    assert report == dict(parts=2, clips=1, unlisted=0)


def test_a_held_face_is_listed_and_a_resting_one_is_not():
    got, _ = block({'Sleep': clip(EyeL={V: fixed(0.5)}), 'Idle': clip(EyeL={U: fixed(1.0), V: fixed(0.0)})})
    assert got['clips'] == {'Sleep': dict(frames=21, fps=30, tracks={'EyeL': [[0, 0.0, -0.5]]})}


def test_a_material_no_mask_lists_is_counted_and_not_written():
    got, report = block({'Attack': clip(BodyB={V: keyed((0, 0.0), (20, 0.5))}, Iris={U: fixed(1.0)})},
                        materials=[material('EyeL'), material('Mouth'), material('BodyB')])
    assert 'BodyB' not in got['parts'] and got['clips'] == {} and report['unlisted'] == 1


def test_an_axis_laid_once_keeps_the_plain_difference():
    got, _ = block({'Hurt': clip(EyeL={U: fixed(1.5), V: fixed(0.25)})}, materials=[material('EyeL', scale=(1.0, 1.0))], layers=MASKS)
    assert got['clips']['Hurt']['tracks']['EyeL'] == [[0, 0.5, -0.25]]
    got, _ = block({'Hurt': clip(EyeL={U: fixed(1.5), V: fixed(0.25)})}, materials=[material('EyeL', scale=(2.0, 2.0))])
    assert got['clips']['Hurt']['tracks']['EyeL'] == [[0, 1.0, -0.5]]


def test_no_layer_no_block():
    got, report = block({'Hurt': HURT}, layers={})
    assert got is None and report['parts'] == 0


def state(path, typ=0, speed=None, transitions=(), states=()):
    s = dict(path=path, type=typ, transitions=list(transitions), states=list(states))
    if speed is not None:
        s['motion'] = dict(clip='eye01', speed=speed)
    return s


def tr(target, start=0.0, exit_time=None, conditions=()):
    return dict(target=target, exit_time_on=exit_time is not None, exit_time=exit_time or 1.0, blend=0.0, start=start, conditions=list(conditions))


def machine(layer):
    top = 'Top/%s_default' % layer
    default = top + '/base/%s_default' % layer
    states = [state(default, transitions=[tr(top + '/x%d' % n, share, conditions=[dict(parameter=layer, test=1, value=n)])
                                          for n, share in ((1, 0.0), (2, 0.125), (3, 0.25))])]
    blink = [state(top + '/eye_blink/Entry', 1, transitions=[tr(top + '/eye_blink/open')]),
             state(top + '/eye_blink/open', speed=1.0, transitions=[tr(top + '/eye_blink/shut', 0.25, 0.01)]),
             state(top + '/eye_blink/shut', speed=1.0, transitions=[tr(top + '/eye_blink/half', 0.125, 0.275)]),
             state(top + '/eye_blink/half', speed=1.0, transitions=[tr(top + '/eye_blink/end', 0.0, 0.1375)]),
             state(top + '/eye_blink/end', speed=1.0, transitions=[tr(top + '/eye_blink/Exit', 0.0, 0.01)]),
             state(top + '/eye_blink/Exit', 2)]
    return state('Top', 4, states=[state(top, states=states + (blink if layer == 'eye01' else []))])


def test_the_blink_is_shut_for_two_frames_and_half_shut_for_one():
    # the eye table: a cell every ten frames of 81
    table = clip(81, EyeL={V: keyed((0, 0.0), (10, 0.25), (20, 0.5), (30, 0.75))})
    got, _ = block({}, machines=dict(eye01=machine('eye01')), tables=dict(eye01=table))
    assert got['blink'] == [[0.0, -0.5, 2], [0.0, -0.25, 1]]


def test_the_expressions_are_the_cells_the_numbered_states_start_at():
    table = clip(81, Mouth={U: fixed(1.0), V: keyed((0, 0.0), (10, 0.25), (20, 0.5))})
    got, _ = block({}, machines=dict(mouth01=machine('mouth01')), tables=dict(mouth01=table))
    assert got['expressions'] == {'mouth': {'1': [0.0, 0.0], '2': [0.0, -0.25], '3': [0.0, -0.5]}}


def test_the_mood_clips_follow_the_attack_clips():
    named = {n: n for n in ('ba10_waitA01', 'fi20_walk01', 'fi21_run01', 'ba20_buturi01', 'ba21_tokusyu01', 'ba30_damageS01', 'ba41_down01',
                            'fi01_wait01', 'kw32_happyA01', 'kw30_hate01', 'kw21_sleepA01')}
    keys = list(ip.clips_from_named(named))
    assert keys[:8] == ['Idle', 'Walk', 'Run', 'Attack', 'Special', 'Hurt', 'Faint', 'FieldIdle']
    assert keys[-4:] == ['ba21_tokusyu01', 'Sleep', 'kw32_happyA', 'kw30_hate']


def test_the_closed_step_is_the_clip_s_cell_less_the_resting_one():
    assert eye_steps.face_shift((1.0, 0.5), (1.0, 0.0), (2.0, 1.0)) == (0.0, 0.5)          # PIKACHU: eye_closed [0.0, -0.5] in glTF
    assert eye_steps.face_shift((1.0, 0.5), (1.0, 0.5), (1.0, 1.0)) == (0.0, 0.0)          # an eye standing shut takes no step


def test_pikachu_s_own_files_hold_keyed_faces_in_the_hit_the_faint_and_the_attack():
    """With your own Let's Go files (FIRERED_LETSGO_ROMFS): the pack through the converter, to the block in the made file."""
    import json, struct, tempfile
    import pytest
    import char2glb
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        pytest.skip('FIRERED_LETSGO_ROMFS is not set')
    pack = os.path.join(romfs, 'bin', 'archive', 'pokemon', 'pm0025_00.gfpak')
    with tempfile.TemporaryDirectory() as t:
        out = os.path.join(t, 'pikachu.glb')
        char2glb.convert(pack, out, clips=ip.clips_for(pack), size_rule=ip.drawn_height, texdir=os.path.join(t, 'tex'))
        with open(out, 'rb') as f:
            data = f.read()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    faces = j['scenes'][0]['extras']['lg_faces']
    assert faces['blink'] == [[0.0, -0.5, 2], [0.0, -0.25, 1]]
    for name in ('Hurt', 'Faint', 'Attack'):
        tracks = faces['clips'][name]['tracks']
        assert len(tracks['EyeL']) > 2 and len(tracks['Mouth']) > 1, (name, tracks)
    assert faces['clips']['Hurt']['tracks']['EyeL'][0] == [0, 0.0, -0.75]
    assert faces['clips']['Sleep']['tracks']['EyeL'] == [[0, 0.0, -0.5]]
    closed = {m['name']: m['extras']['lg'].get('eye_closed') for m in j['materials'] if m['name'] in ('EyeL', 'EyeR')}
    assert closed == {'EyeL': [0.0, -0.5], 'EyeR': [0.0, -0.5]}
