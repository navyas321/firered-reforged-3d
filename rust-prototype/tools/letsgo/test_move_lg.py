"""Let's Go's move timeline read into the move form (moves/FORM.md), on made-up timelines: nothing here is from either game."""
import struct

from moves import lg


def f(x):
    return struct.unpack('<I', struct.pack('<f', x))[0]


def record(start, end, track, op, words=(), text=None, text_size=256):
    body = (text.encode().ljust(text_size, b'\0') if text else b'') + struct.pack('<%dI' % len(words), *[w & 0xFFFFFFFF for w in words])
    return struct.pack('<IIII', start, end, track, op << 16) + body


def timeline(*records):
    return b'SESD' + struct.pack('<III', 3, 0, 200) + b''.join(records) + struct.pack('<I', 0xFFFFFFFF)


def test_an_attack_motion_is_the_users_clip_at_its_frame():
    move = lg.read(timeline(record(30, 30, 10, 0x14, (0, 41))), 7)
    assert (move['move'], move['game'], move['rate'], move['end']) == (7, 'letsgo', 60, 200)
    assert move['steps'] == [{'at': 30, 'to': 30, 'do': 'attack_motion', 'who': 0, 'motion': 41}]


def test_a_camera_gives_whom_it_looks_from_its_place_and_its_time():
    words = (1, 5, f(280), f(80), f(400), f(0), f(30), f(0), f(0), 100, 1, 1, 1, 0, 3, 1, 1, 1, 1, 1, 1)
    move = lg.read(timeline(record(21, 27, 0x70000A, 0x24, words)), 7)
    assert move['steps'] == [{'at': 21, 'to': 27, 'do': 'camera_to', 'who': 1, 'node': 5, 'pos': [280.0, 80.0, 400.0],
                              'look': [0.0, 30.0, 0.0], 'fov': 0.0, 'rate': 100, 'ease': 3, 'by_size': 1, 'variant': 0x70}]


def test_a_particle_carries_its_handle_and_its_place_is_bound_to_it():
    # words 12 to 14 are the axes, read since EARTH POWER's mend (BUG-5e1a7c35): all on, so none is said
    place = (1, 5, f(0), f(10), f(0), 100, 0, 0, 1, 1, 0, 0, 1, 1, 1)
    move = lg.read(timeline(record(49, 84, 12, 0x36, (0, 0, 2, 6, 0), text='data:/bin/battle/waza/particle/ew999/ew999_hit.ptcl'),
                            record(49, 49, 12, 0x3a, place),
                            record(49, 49, 12, 0x3e, (f(0.5), f(0.5), f(0.5), 1, 0))), 999)
    assert move['steps'] == [
        {'at': 49, 'to': 84, 'do': 'particle', 'handle': 12, 'file': 'ew999_hit.ptcl', 'draw_type': 2},      # (the record's third word: how it is drawn)
        {'at': 49, 'to': 49, 'do': 'particle_place', 'handle': 12, 'who': 1, 'node': 5, 'pos': [0.0, 10.0, 0.0], 'rate': 100, 'ease': 0},
        {'at': 49, 'to': 49, 'do': 'particle_scale', 'handle': 12, 'scale': [0.5, 0.5, 0.5], 'relative': 1, 'ease': 0}]


def test_an_unnamed_record_is_counted_and_never_guessed():
    move = lg.read(timeline(record(5, 5, 1, 0x78, (1, 1, 0, 0, 0, 0)), record(9, 9, 1, 0x78, (1, 1, 0, 0, 0, 0))), 1)
    assert move['steps'] == [] and move['unread'] == [{'code': '0x78', 'count': 2, 'frames': [5, 9]}]
    assert move['counts'] == {'read': 0, 'likely': 0, 'unread': 2}


def test_a_step_named_only_likely_says_so_in_the_counts():
    move = lg.read(timeline(record(50, 85, 8, 0x2a, (f(0), f(1), f(5), 1, 1, 1))), 1)
    assert move['steps'] == [{'at': 50, 'to': 85, 'do': 'camera_shake', 'srate': 0.0, 'erate': 1.0, 'dec': 5.0, 'axis': 1, 'who': 1}]
    assert move['counts'] == {'read': 1, 'likely': 1, 'unread': 0}


def test_a_sound_is_kept_as_a_time_mark_and_a_negative_word_stays_negative():
    move = lg.read(timeline(record(1, 1, 0, 0x70, (7,), text='Play_SE_made', text_size=64),
                            record(2, 2, 11, 0x55, (f(-60), f(180), f(0), 1, 0))), 1)
    assert move['steps'] == [{'at': 1, 'to': 1, 'do': 'sound', 'cue': 'Play_SE_made'},
                             {'at': 2, 'to': 2, 'do': 'model_turn', 'handle': 11, 'rot': [-60.0, 180.0, 0.0], 'relative': 1, 'ease': 0}]


def test_the_record_beside_a_sound_says_whom_it_is_heard_from():
    """Let's Go's 0x78 stands on a sound cue's frame and track (332 of 332); its second word is the side of the particle
    placed at that frame (143 of 144): 0 the user, 1 the target (a reading of the files)."""
    def cue(at, track, name):
        return record(at, at, track, 0x70, (7,), text=name, text_size=64)

    def beside(at, track, who):
        return record(at, at, track, 0x78, (1, who, 0, 0, 0, 0))

    move = lg.read(timeline(cue(10, 3, 'a'), beside(10, 3, 1), cue(20, 3, 'b'), beside(20, 3, 0), cue(30, 3, 'c'), beside(30, 4, 1)), 1)
    assert [(s['cue'], s.get('heard')) for s in move['steps']] == [('a', 1), ('b', 0), ('c', None)]


def test_a_particle_records_fifth_word_after_its_path_is_the_frames_it_has_already_run():
    """AURORA BEAM's beam on the target holds 80 there, nearly every other move's record 0 (a reading: the place of a move's
    pre-run, as a scene's record holds it in its own)."""
    def of(words):
        return lg.read(timeline(record(43, 89, 4, 0x36, words, text='data:/bin/battle/waza/particle/ew062/ew062_df_bullet.ptcl')), 62)['steps'][0]
    assert of((0, 0, 0, 6, 80))['ahead'] == 80
    assert 'ahead' not in of((0, 0, 2, 6, 0))


def test_a_particle_bound_to_a_model_and_a_models_light_are_read():
    name = struct.unpack('<III', b'made_node'.ljust(12, b'\0'))
    follow = (50,) + name + (0, 0, 0, 0, 0, 1, 0, 1, f(1), f(2), f(3), 0, 0, 0)
    move = lg.read(timeline(record(4, 4, 1, 0x3c, (19, 0, 0, 0, 0, 0, 0, 0, 0, 0)), record(9, 9, 1, 0x44, follow),
                            record(11, 11, 2, 0x62, (0, f(-0.25), f(-0.5), f(-0.2), 0, 0))), 7)
    assert [s['do'] for s in move['steps']] == ['particle_to_model', 'particle_follow_model', 'model_light']
    to, bound, light = move['steps']
    assert (to['model'], bound['model']) == (19, 50)                                    # each names its model
    assert bound['point_of'] == 'made_node'
    assert (bound['on_pos'], bound['on_turn'], bound['on_scale'], bound['offset']) == (1, 0, 1, [1.0, 2.0, 3.0])
    assert light['dir'] == [-0.25, -0.5, -0.2] and move['counts']['likely'] == 3


def test_a_record_without_words_on_a_particles_track_stops_it():
    made = lg.step(lg.timeline.Record(0, 58, 58, 3, 0x37, b''))
    assert made == {'at': 58, 'to': 58, 'do': 'particle_stop', 'handle': 3, 'likely': True}


def test_a_special_turn_gives_who_turns_and_the_spot_it_turns_to():
    params = struct.pack('<9I', 0, 1, 0, 0, 0, 1, 1, 0, 0)
    made_step = lg.step(lg.timeline.Record(0, 0, 9, 1, 0x0a, params))
    assert made_step == {'at': 0, 'to': 9, 'do': 'turn_special', 'who': 0, 'spot': 1, 'likely': True}


def test_record_0x47_turns_a_particles_auto_turn_on():
    made_step = lg.step(lg.timeline.Record(0, 66, 66, 2, 0x47, struct.pack('<I', 1)))
    assert made_step == {'at': 66, 'to': 66, 'do': 'particle_auto_turn', 'handle': 2, 'on': 1, 'likely': True}


def test_a_particle_to_a_model_names_the_models_group():
    params = struct.pack('<I', 19) + b'locator'.ljust(36, b'\0')
    made_step = lg.step(lg.timeline.Record(0, 11, 11, 0x14, 0x3c, params))
    assert made_step == {'at': 11, 'to': 11, 'do': 'particle_to_model', 'handle': 0x14, 'model': 19, 'likely': True}


def test_a_particle_let_go_by_its_model_names_no_model():
    params = struct.pack('<I', 0xffffffff) + b'made'.ljust(36, b'\0') + struct.pack('<6I', 0, 0, 0, 0, 0, 0)
    assert lg.step(lg.timeline.Record(0, 30, 30, 2, 0x44, params))['model'] == -1


def test_record_0xbc_gives_each_hits_own_frames():
    words = (0, 60, 64, 102) + (0,) * 8
    move = lg.read(timeline(record(0, 0, 0, 0xbc, words)), 3)
    assert move['hits'] == [[0, 60], [64, 102]] and move['unread'] == [] and move['steps'] == []
    assert 'hits' not in lg.read(timeline(record(0, 0, 0, 0xbc, (0,) * 12)), 3)


def test_a_models_state_record_carries_the_name_it_gives():
    move = lg.read(timeline(record(33, 50, 4, 0x4d, (0, 0, 0, 0), text='data:/bin/battle/waza/model/made/made_hand.gfbmdl'),
                            record(33, 50, 4, 0x6a, text='made_hand', text_size=64)), 7)
    assert [(s['do'], s.get('state')) for s in move['steps']] == [('model', None), ('model_state', 'made_hand')]


def test_the_record_of_the_pokemons_voice_is_its_cry():
    move = lg.read(timeline(record(36, 36, 1, 0x74, (1, 0, 0))), 7)
    assert move['steps'] == [{'at': 36, 'to': 36, 'do': 'cry'}] and move['counts']['likely'] == 1


def test_the_screens_glow_is_read_with_its_strength_threshold_and_reset():
    move = lg.read(timeline(record(85, 100, 1, 0x8c, (0, f(50.0), f(0.8), 0)), record(111, 145, 1, 0x8c, (1, f(2.0), f(0.5), 0))), 404)
    assert move['unread'] == [] and move['counts']['likely'] == 0
    assert move['steps'] == [{'at': 85, 'to': 100, 'do': 'glare', 'reset': 0, 'luminance': 50.0, 'threshold': 0.8},
                             {'at': 111, 'to': 145, 'do': 'glare', 'reset': 1, 'luminance': 2.0, 'threshold': 0.5}]


def test_the_record_that_turns_a_model_to_face_a_pokemon_is_read():
    move = lg.read(timeline(record(22, 22, 1, 0x56, (1, 5, 0, 1, 0)), record(23, 23, 2, 0x56, (1, 0, f(180.0), 0, 0))), 40)
    assert move['unread'] == [] and move['counts']['likely'] == 0
    assert move['steps'] == [{'at': 22, 'to': 22, 'do': 'model_turn_to', 'handle': 1, 'toward': 1, 'node': 5, 'degrees': 0.0, 'vertical': 1, 'ease': 0},
                             {'at': 23, 'to': 23, 'do': 'model_turn_to', 'handle': 2, 'toward': 1, 'node': 0, 'degrees': 180.0, 'vertical': 0, 'ease': 0}]


def test_the_record_by_which_a_model_goes_with_a_pokemons_point_is_read():
    move = lg.read(timeline(record(113, 113, 0, 0x5c, (1, 1, 5, 0, 0, 0, 1, 0)), record(1, 1, 0x6F0000, 0x5c, (1, 0, 5, 0, f(-3.5), 0, 1, 0))), 406)
    assert move['unread'] == [] and move['counts']['likely'] == 2
    assert move['steps'] == [{'at': 1, 'to': 1, 'do': 'model_follow', 'handle': 0, 'on': 1, 'who': 0, 'node': 5, 'offset': [0.0, -3.5, 0.0], 'variant': 111},
                             {'at': 113, 'to': 113, 'do': 'model_follow', 'handle': 0, 'on': 1, 'who': 1, 'node': 5, 'offset': [0.0, 0.0, 0.0]}]


def test_the_record_that_keeps_a_pokemon_unseen_between_two_turns_is_read():
    move = lg.read(timeline(record(72, 72, 0, 0xb9, (0, 0))), 91)
    assert move['unread'] == [] and move['steps'] == [{'at': 72, 'to': 72, 'do': 'away', 'who': 0, 'visible': 0}]


def test_a_reading_from_the_files_alone_reads_nothing_until_its_number_is_confirmed(monkeypatch):
    speed = lg.timeline.Record(20, 20, 20, 5, 0x69, struct.pack('<2I', f(0.9), 0))
    shown = lg.timeline.Record(170, 170, 170, 0, 0x1b, struct.pack('<I', 1))
    monkeypatch.setattr(lg, 'CONFIRMED', ())
    assert [lg.step(r) for r in (speed, shown)] == [None, None]
    monkeypatch.setattr(lg, 'CONFIRMED', (0x69, 0x1b))
    assert [lg.step(r) for r in (speed, shown)] == [
        {'at': 20, 'to': 20, 'do': 'model_speed', 'handle': 5, 'speed': 0.9, 'likely': True},
        {'at': 170, 'to': 170, 'do': 'visible_others', 'visible': 1, 'likely': True}]


def test_a_models_own_speed_is_read():
    # IRON TAIL's tail model: it was the one record that kept the move in the game's own look.
    speed = lg.timeline.Record(31, 31, 31, 8, 0x69, struct.pack('<2I', f(0.7), 0))
    assert 0x69 in lg.CONFIRMED
    assert lg.step(speed)['do'] == 'model_speed'


def test_a_move_that_says_two_things_by_the_side_gives_each_side_its_own_once_that_is_confirmed(monkeypatch):
    particle = dict(op=0x36, words=(0, 0, 2, 6, 0))
    data = timeline(record(49, 84, 0x14000C, text='data:/bin/battle/waza/particle/ew999/ew999_horn.ptcl', **particle),
                    record(49, 84, 0x15000C, text='data:/bin/battle/waza/particle/ew999/ew999_horn_Reverse.ptcl', **particle),
                    record(90, 99, 0x15000D, text='data:/bin/battle/waza/particle/ew999/ew999_lone.ptcl', **particle))
    said = lambda: [(s['file'][6:-5], s.get('variant'), s.get('user')) for s in lg.read(data, 999)['steps']]
    assert said() == [('horn', 20, None), ('horn_Reverse', 21, None), ('lone', 21, None)]
    monkeypatch.setattr(lg, 'CONFIRMED', ('side',))
    assert said() == [('horn', None, 0), ('horn_Reverse', None, 1), ('lone', 21, None)]


def test_the_spot_camera_reads_the_same_from_both_games():
    from moves import bd
    words = (2, f(600), f(250), f(900), f(0), f(60), f(100), f(40), 1, 1, 0)
    lets_go = lg.read(timeline(record(10, 20, 10, 0x25, words)), 57)
    command = {'StartFrame': 10, 'EndFrame': 20, 'group': 0, 'IsActive': 1, 'Macro': {'Name': 'CameraMoveSpecialPos', 'Values': [
        {'Name': k, 'Values': v.split(',')} for k, v in dict(posTrg='2', pos='600,250,900', trg='0,60,100', fov='40', move='0').items()]}}
    diamond = bd.convert([command], 57)
    wanted = {'at': 10, 'to': 20, 'do': 'camera_spot', 'spot': 2, 'pos': [600.0, 250.0, 900.0], 'look': [0.0, 60.0, 100.0], 'fov': 40.0, 'ease': 0}
    assert [{k: v for k, v in s.items() if k != 'likely'} for s in lets_go['steps']] == [wanted]
    assert diamond['steps'] == [wanted]


def test_the_look_at_camera_reads_the_same_from_both_games():
    from moves import bd
    lets_go = lg.read(timeline(record(0, 33, 10, 0x29, (1, 8))), 70)
    command = {'StartFrame': 0, 'EndFrame': 33, 'group': 0, 'IsActive': 1, 'Macro': {'Name': 'CameraRotatePosPoke', 'Values': [
        {'Name': 'posTrg', 'Values': ['1']}, {'Name': 'move', 'Values': ['8']}]}}
    wanted = {'at': 0, 'to': 33, 'do': 'camera_look_at', 'who': 1, 'ease': 8}
    assert [{k: v for k, v in s.items() if k != 'likely'} for s in lets_go['steps']] == [wanted]
    assert bd.convert([command], 70)['steps'] == [wanted]


def test_a_particle_records_third_word_after_its_path_is_how_it_is_drawn():
    def of(words):
        return lg.read(timeline(record(43, 89, 4, 0x36, words, text='data:/bin/battle/waza/particle/ew153/ew153_gamen_bom.ptcl')), 153)['steps'][0]
    assert of((0, 0, 1, 6, 0))['draw_type'] == 1
    assert 'draw_type' not in of((0, 0, 0, 6, 0))


def test_a_places_size_word_is_read():
    """Word 7 of a place record (0x3a, 0x51) and word 11 of a camera's (0x24): 1 sizes it by the body it stands on; 0 is not said."""
    def place(flag):
        return (1, 5, f(0), f(10), f(0), 100, 0, flag, 1, 1, 0, 0, 1, 1, 0)
    camera = (1, 5, f(280), f(80), f(400), f(0), f(30), f(0), f(0), 100, 1, 0, 1, 0, 3, 1, 1, 1, 1, 1, 1)
    steps = lg.read(timeline(record(1, 1, 12, 0x3a, place(1)), record(2, 2, 12, 0x3a, place(0)), record(3, 3, 13, 0x51, place(1)),
                             record(4, 4, 0x70000A, 0x24, camera)), 7)['steps']
    assert [s.get('by_size') for s in steps] == [1, None, 1, None]


def test_a_follow_record_names_its_pokemon():
    """Word 1 of 0x45 is the Pokemon whose point the particle stands at."""
    step = lg.read(timeline(record(10, 10, 12, 0x45, (1, 1, 15, f(0), f(0), f(5), 0, 1))), 7)['steps'][0]
    assert (step['do'], step['whom'], step['node'], step['offset']) == ('particle_follow', 1, 15, [0.0, 0.0, 5.0])


def test_a_follow_of_a_model_brings_its_own_turn():
    """Words 15 to 17 of 0x44 are the follower's own turn beside its model, in degrees (SOLAR BEAM's beam, 40 and -10); none is nothing."""
    words = lambda *turn: (19,) + (0,) * 8 + (1, 1, 0, f(0), f(0), f(0)) + tuple(map(f, turn))
    turned = lg.read(timeline(record(10, 10, 8, 0x44, words(40, -10, 0))), 76)['steps'][0]
    assert (turned['do'], turned['model'], turned['on_turn'], turned['turn']) == ('particle_follow_model', 19, 1, [40.0, -10.0, 0.0])
    assert 'turn' not in lg.read(timeline(record(10, 10, 8, 0x44, words(0, 0, 0))), 76)['steps'][0]


def test_record_0x6e_shakes_a_model():
    move = lg.read(timeline(record(24, 39, 10, 0x6e, (f(150), f(150), f(0), f(0.5), 1))), 7)
    assert move['steps'] == [{'at': 24, 'to': 39, 'do': 'model_shake', 'handle': 10, 'srate': 150.0, 'erate': 150.0, 'sdec': 0.0,
                              'edec': 0.5, 'axis': 1}]


def test_one_trainer_is_put_out_of_sight_by_its_number_and_shown_again():
    from moves import form, made

    move = lg.read(timeline(record(0, 0, 0, 0xa6, (0, 0)), record(0, 0, 0, 0xa6, (2, 0)), record(110, 110, 0, 0xa6, (0, 1))), 339)
    assert [(s['do'], s['trainer'], s['visible']) for s in move['steps']] == [('trainer_seen', 0, 0), ('trainer_seen', 2, 0), ('trainer_seen', 0, 1)]
    assert move['unread'] == [] and form.check(move) == [] and made.lacks(move, {}, {}) == []
    assert [u['code'] for u in lg.read(timeline(record(0, 0, 0, 0xa6, (4, 1))), 58)['unread']] == ['0xa6']
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'trainer_seen'}
        assert made.lacks(move, {}, {}) == ['step trainer_seen']
    finally:
        made.lg_particles.ON = on


def test_a_turn_to_face_runs_by_the_ease_its_record_holds():
    # Word 4, the number Brilliant Diamond's same command calls `move`.
    move = lg.read(timeline(record(5, 16, 0, 0x09, words=(0, 1, 0, 0, 9))), 18)
    assert move['steps'] == [{'at': 5, 'to': 16, 'do': 'turn_to', 'who': 0, 'toward': 1, 'ease': 9}]


def test_a_move_to_names_the_axes_it_goes_along():
    # Words 12 to 14: Brilliant Diamond's `enableElem`. All three on says nothing.
    words = lambda x, y, z: (0, 1, 0, 0, 0, 0, 100, 0, 0, 1, 1, 8, x, y, z)
    move = lg.read(timeline(record(5, 16, 0, 0x03, words=words(1, 0, 1)), record(5, 16, 0, 0x03, words=words(1, 1, 1))), 34)
    assert [s.get('axes') for s in move['steps']] == [[1, 0, 1], None]


def test_a_pair_of_model_lights_is_not_marked_by_side():
    steps = [{'do': 'model_light', 'at': 30, 'handle': 11, 'variant': 20}, {'do': 'model_light', 'at': 30, 'handle': 11, 'variant': 21}]
    lg.by_side(steps)
    assert [s.get('variant') for s in steps] == [20, 21] and not any('user' in s for s in steps)


def test_a_travelling_place_takes_its_easing_from_word_11():
    """Words 6 and 11 of a place record (0x3a, 0x51) are isFlip and the travel's easing (Brilliant Diamond's names for the same record)."""
    def place(flip, easing):
        return (1, 5, f(0), f(10), f(0), 100, flip, 0, 1, 1, 0, easing, 1, 1, 1)
    steps = lg.read(timeline(record(1, 30, 12, 0x3a, place(0, 9)), record(31, 60, 12, 0x3a, place(1, 0)), record(61, 90, 13, 0x51, place(1, 8))), 7)['steps']
    assert [s['ease'] for s in steps] == [9, 0, 8]


def test_a_bodys_spot_says_whether_it_is_from_where_the_body_stands():
    # FLY's two (BUG-5e1a7bb2): up to a place at 0; at 44 one metre up and two back from where he hangs, which ends on word 4 set.
    move = lg.read(timeline(record(0, 10, 0, 0x02, (0, f(0), f(600), f(0), 0, 0, 0, 11, 0, 0, 0)),
                            record(44, 108, 0, 0x02, (0, f(0), f(100), f(-200), 1, 1, 1, 11, 0, 0, 0))), 19)
    assert [(s['at'], s['relative']) for s in move['steps']] == [(0, 0), (44, 1)]
