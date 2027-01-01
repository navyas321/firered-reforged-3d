"""Brilliant Diamond's move sequence read into the move form, on made-up commands: nothing here is from either game."""
from moves import bd, form, made


def command(start, name, group=0, end=None, active=1, **values):
    return {'StartFrame': start, 'EndFrame': start if end is None else end, 'group': group, 'IsActive': active,
            'Macro': {'Name': name, 'Values': [{'Name': k, 'Values': v.split(',')} for k, v in values.items()]}}


def test_an_attack_motion_is_the_same_step_as_lets_gos():
    move = bd.convert([command(17, 'PokemonAttackMotion', motion='41', trg='0')], 7)
    assert (move['move'], move['game'], move['rate']) == (7, 'bdsp', 30)
    assert move['steps'] == [{'at': 17, 'to': 17, 'do': 'attack_motion', 'who': 0, 'motion': 41}]
    assert move['end'] == 17


def test_steps_come_in_time_order_and_a_particle_owns_its_groups_place():
    move = bd.convert([command(42, 'ParticleCreate', group=12, end=118, file='made_hit.ptcl'),
                       command(7, 'ParticleCreate', group=10, end=47, file='made_start.ptcl'),
                       command(42, 'ParticleMoveRelativePoke', group=12, trg='1', node='5', pos='0,10,0', rate='100', move='0')], 7)
    assert [(s['at'], s['do'], s.get('handle')) for s in move['steps']] == [(7, 'particle', 10), (42, 'particle', 12), (42, 'particle_place', 12)]
    assert move['steps'][2] == {'at': 42, 'to': 42, 'do': 'particle_place', 'handle': 12, 'who': 1, 'node': 5, 'pos': [0.0, 10.0, 0.0],
                                'rate': 100, 'ease': 0}
    assert move['end'] == 118


def test_a_command_of_no_kind_is_named_and_counted_and_an_inactive_one_is_nothing():
    move = bd.convert([command(2, 'MadeUpCommand', weight='0.5'), command(9, 'MadeUpCommand', weight='0'),
                       command(3, 'PokemonMotion', active=0, trg='1', motion='16'), command(0, 'DummyLabel'),
                       command(0, 'SoundLoadBank', event='made')], 7)
    assert move['steps'] == []
    assert move['unread'] == [{'code': 'MadeUpCommand', 'count': 2, 'frames': [2, 9]}]
    assert move['counts'] == {'read': 0, 'likely': 0, 'unread': 2}


def test_a_sequence_of_a_label_alone_is_empty():
    assert bd.empty([command(0, 'DummyLabel', end=25)]) is True
    assert bd.empty([command(0, 'DummyLabel'), command(3, 'HitBack', trg='1')]) is False


def test_a_tint_gives_both_its_colours():
    move = bd.convert([command(53, 'PokemonShaderCol', end=59, trg='1', start_col='1,1,1', start_pow='0', end_col='1,0.5,0', end_pow='0.8')], 7)
    assert move['steps'] == [{'at': 53, 'to': 59, 'do': 'tint', 'who': 1, 'colour_from': [1.0, 1.0, 1.0], 'power_from': 0.0,
                              'colour_to': [1.0, 0.5, 0.0], 'power_to': 0.8}]


def test_the_two_commands_that_say_their_meaning_are_read():
    move = bd.convert([command(9, 'CameraResetFieldAll', move='0'), command(1, 'DprPokemonVisibleOther', trg='1', visible='0')], 7)
    assert move['steps'] == [{'at': 1, 'to': 1, 'do': 'visible_others', 'who': 1, 'visible': 0},
                             {'at': 9, 'to': 9, 'do': 'camera_reset', 'ease': 0, 'all': 1}]
    assert move['unread'] == []


def test_one_trainers_place_hidden_hides_the_trainers():
    command = {'Macro': {'Name': 'TrainerDisp', 'Values': [{'Name': 'trg', 'Values': ['2']}, {'Name': 'isDisp', 'Values': ['0']}]},
               'IsActive': True, 'StartFrame': 3, 'EndFrame': 3, 'group': 0}
    made = bd.convert([command], 1)
    assert made['steps'] == [{'at': 3, 'to': 3, 'do': 'trainers', 'visible': 0, 'who': 2}] and not made['unread']


def test_a_chain_attacks_windows_are_each_hits_own_part():
    define = command(0, 'SpecialChainAttakDefine', start1='0', end1='39', start2='40', end2='69', start3='0', end3='0')
    move = bd.convert([define, command(5, 'HitBack', trg='1'), command(43, 'HitBack', trg='1', end=90)], 7)
    assert move['hits'] == [[0, 39], [40, 69]] and move['unread'] == []
    assert 'hits' not in bd.convert([command(5, 'HitBack', trg='1')], 7)


def test_a_special_turns_values_are_who_and_the_spot():
    command = {'Macro': {'Name': 'PokemonRotateSpecialPos', 'Values': [{'Name': 'pos', 'Values': ['1']}, {'Name': 'trgPoke', 'Values': ['0']}]},
               'IsActive': True, 'StartFrame': 5, 'EndFrame': 16, 'group': 1}
    assert bd.convert([command], 178)['steps'] == [{'at': 5, 'to': 16, 'do': 'turn_special', 'who': 0, 'spot': 1}]


def test_the_screen_feedbacks_two_commands_are_read_at_their_frames():
    """The kept picture: on and off, and how much of it shows, its size, turn and colour."""
    values = dict(weight='0.500000', Scale='0.950000', Rotation='-2.000000', Brightness='1.100000', Contrast='1.050000',
                  Saturation='0.900000', Hue='1.000000', move='6', subCamera='0')
    move = bd.convert([command(2, 'EffFeedbackEffectFlg', enable='1', subCamera='0'),
                       command(5, 'EffFeedbackEffectSet', end=8, **values),
                       command(75, 'EffFeedbackEffectFlg', enable='0')], 172)
    assert move['unread'] == []
    assert move['steps'] == [
        {'at': 2, 'to': 2, 'do': 'feedback_on', 'visible': 1},
        {'at': 5, 'to': 8, 'do': 'feedback', 'weight': 0.5, 'zoom': 0.95, 'turn': -2.0, 'bright': 1.1, 'contrast': 1.05,
         'saturation': 0.9, 'hue': 1.0, 'way': 6},
        {'at': 75, 'to': 75, 'do': 'feedback_on', 'visible': 0}]
    assert form.check(move) == []


def test_a_sound_command_that_names_no_event_is_no_sound():
    move = bd.convert([command(3, 'Sound3DPostEvent', event=''), command(4, 'SoundPostEvent', event='Play_made')], 7)
    assert [s['cue'] for s in move['steps']] == ['Play_made'] and move['end'] == 4


def test_the_voice_command_is_the_pokemons_cry_and_a_species_own_voice_event_is_the_same_voice():
    move = bd.convert([command(16, 'Sound3DPlayVoice', trg='0', voiceType='00'), command(16, 'Sound3DPostEvent', event='Play_PV_Btl_999_00_00'),
                       command(19, 'SoundPostEvent', event='Play_made')], 7)
    assert [(s['do'], s.get('who'), s.get('cue')) for s in move['steps']] == [('cry', 0, None), ('sound', None, 'Play_made')]


def test_the_radial_blurs_two_commands_are_read_at_their_frames():
    move = bd.convert([command(27, 'PostEffectRadialBlurFlg', isEnable='1'),
                       command(28, 'PostEffectRadialBlurSet', end=34, center='0.500000,0.250000,0.000000', intensity='0.080000', numSamples='3', move='0'),
                       command(62, 'PostEffectRadialBlurFlg', isEnable='0')], 9)
    assert move['unread'] == [] and form.check(move) == []
    assert move['steps'] == [
        {'at': 27, 'to': 27, 'do': 'blur_on', 'visible': 1},
        {'at': 28, 'to': 34, 'do': 'blur', 'pos': [0.5, 0.25, 0.0], 'weight': 0.08, 'samples': 3},
        {'at': 62, 'to': 62, 'do': 'blur_on', 'visible': 0}]


def test_the_colour_all_particles_are_multiplied_by_is_read():
    move = bd.convert([command(3, 'DprParticleMultiplyColorSet', end=9, col='1.000000,0.500000,0.000000', alpha='0.500000', move='0', reset='0')], 9)
    assert move['unread'] == [] and form.check(move) == []
    assert move['steps'] == [{'at': 3, 'to': 9, 'do': 'tint_particles', 'colour': [1.0, 0.5, 0.0], 'alpha': 0.5, 'reset': 0}]


def test_a_models_animation_settings_file_is_read():
    move = bd.convert([command(2, 'ModelCreate', group=3, file='x/made_hand'), command(2, 'ModelSetAnimationConfig', group=3, file='anm/made_hand.gfbanmcfg')], 9)
    assert move['unread'] == [] and form.check(move) == []
    assert move['steps'][1] == {'at': 2, 'to': 2, 'do': 'model_config', 'handle': 3, 'file': 'anm/made_hand.gfbanmcfg'}


def test_the_screens_glow_keeps_its_strength_and_threshold():
    move = bd.convert([command(12, 'EffGlareControl', end=21, move='0', reset='0', luminance='20.000000', threshold='0.800000')], 7)
    assert move['steps'] == [{'at': 12, 'to': 21, 'do': 'glare', 'luminance': 20.0, 'threshold': 0.8, 'reset': 0}]
    assert not move.get('unread')


def test_the_lens_command_puts_its_particle_before_the_lens():
    move = bd.convert([command(3, 'ParticlCameraAutoRotate', group=9, end=30, length='30', ofs='0,-3,0')], 195)
    assert move['unread'] == []
    step = move['steps'][0]
    assert (step['do'], step['handle'], step['length'], step['ofs']) == ('particle_lens', 9, 30.0, [0.0, -3.0, 0.0])


def test_the_lens_command_holds_no_move():
    assert made.lacks({'steps': [{'do': 'particle_lens', 'at': 0, 'to': 1, 'handle': 1}], 'unread': []}, {}, {}) == []


def test_the_cameras_pan_and_orbit_are_read():
    move = bd.convert([command(41, 'CameraRotatePos', end=59, angle='7', move='6'), command(70, 'CameraRotateTrg', angle='-80', move='2')], 296)
    assert move['unread'] == []
    assert [(s['do'], s['at'], s['to'], s['angle'], s['ease']) for s in move['steps']] == [('camera_pan', 41, 59, 7.0, 6), ('camera_orbit', 70, 70, -80.0, 2)]
    assert made.lacks({'steps': move['steps'], 'unread': []}, {}, {}) == []


def test_a_particle_started_on_the_screen_says_so():
    of = lambda kind: bd.convert([command(1, 'ParticleCreate', group=3, end=9, file='made_screen.ptcl', drawType=kind)], 7)['steps'][0]
    assert of('1')['draw_type'] == 1 and of('2')['draw_type'] == 2
    assert 'draw_type' not in of('0')


def test_a_set_to_be_taken_away_at_its_steps_end_says_so():
    """design/flame-wheel-hub-white-1231.md 2a (BUG-5e1a7c56, D-2371): ParticleCreate's deleteType 1."""
    of = lambda **kind: bd.convert([command(8, 'ParticleCreate', group=3, end=52, file='made_ringfire.ptcl', **kind)], 7)['steps'][0]
    assert of(deleteType='1')['delete'] == 1
    assert 'delete' not in of(deleteType='0') and 'delete' not in of()


def test_the_stencil_commands_are_steps_that_say_on_or_off():
    move = bd.convert([command(0, 'EffStencilBufferEnable'), command(52, 'EffStencilBufferDisable')], 7)
    assert [(s['at'], s['do'], s['on']) for s in move['steps']] == [(0, 'stencil', 1), (52, 'stencil', 0)] and move['unread'] == []


def test_a_particle_put_at_a_standing_spot_is_read_and_can_be_switched_off():
    move = bd.convert([command(6, 'ParticleCreate', group=2, end=30, file='made_hit.ptcl'),
                       command(6, 'ParticleMoveSpecialPos', group=2, pos='2', ofs='0,5,700', move='0', isFlip='1', isRot='1')], 7)
    assert move['unread'] == []
    assert move['steps'][1] == {'at': 6, 'to': 6, 'do': 'particle_spot', 'handle': 2, 'spot': 2, 'pos': [0.0, 5.0, 700.0], 'ease': 0}
    lacking = {'steps': [{'do': 'particle_spot', 'handle': 2}], 'unread': []}
    assert made.lacks(lacking, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'particle_spot'}
        assert made.lacks(lacking, {}, {}) == ['step particle_spot']
    finally:
        made.lg_particles.ON = on


def test_the_hiding_of_the_scenes_own_effects_draws_nothing_and_can_be_switched_off():
    move = bd.convert([command(0, 'SpecialObjectRenderVisible', end=40, background='1', fieldEff='0', groundEff='0', trgRender='0')], 7)
    assert [u['code'] for u in move['unread']] == ['SpecialObjectRenderVisible']
    assert made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'scene_hidden'}
        assert made.lacks(move, {}, {}) == ['unread SpecialObjectRenderVisible']
    finally:
        made.lg_particles.ON = on


def test_the_scaling_of_a_blur_we_do_not_draw_holds_no_move_back_and_can_be_switched_off():
    move = bd.convert([command(12, 'DprSetDOFSensorScale', move='0', scale='0.000000')], 7)
    assert [u['code'] for u in move['unread']] == ['DprSetDOFSensorScale']
    assert made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'blur_not_drawn'}
        assert made.lacks(move, {}, {}) == ['unread DprSetDOFSensorScale']
    finally:
        made.lg_particles.ON = on


def test_a_motion_by_its_slot_in_the_models_clip_list_is_the_attack_or_the_special_clip():
    # A Brilliant Diamond Pokemon's animation player holds its clips in fixed slots: 5 is ba20_buturi01, 8 is ba21_tokusyu01.
    move = bd.convert([command(12, 'DprPokemonMotionIndex', trg='0', index='5', startTime='0.000000', duration='0.000000'),
                       command(38, 'DprPokemonMotionIndex', trg='1', index='8', startTime='0.000000', duration='0.000000')], 7)
    assert [(s['do'], s['who'], s['index']) for s in move['steps']] == [('clip_slot', 0, 5), ('clip_slot', 1, 8)]
    assert made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'clip_slot'}
        assert made.lacks(move, {}, {}) == ['step clip_slot']
    finally:
        made.lg_particles.ON = on
    other = bd.convert([command(12, 'DprPokemonMotionIndex', trg='0', index='24', startTime='0.000000', duration='0.000000')], 7)
    assert made.lacks(other, {}, {}) == ['step clip_slot']           # a slot whose clip is not one of the two
    late = bd.convert([command(12, 'DprPokemonMotionIndex', trg='0', index='5', startTime='0.500000', duration='0.000000')], 7)
    assert made.lacks(late, {}, {}) == ['step clip_slot']            # a clip begun part way through is not played


def test_a_model_at_a_standing_spot_is_read_as_a_particle_set_there_is():
    move = bd.convert([command(1, 'ModelMoveSpecialPos', pos='2', ofs='0.000000,200.000000,-150.000000', move='0')], 7)
    assert [(s['do'], s['spot'], s['pos']) for s in move['steps']] == [('model_spot', 2, [0, 200, -150])]
    assert made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'model_spot'}
        assert made.lacks(move, {}, {}) == ['step model_spot']
    finally:
        made.lg_particles.ON = on


def test_a_model_made_in_one_frame_stands_until_it_is_deleted():
    move = bd.convert([command(9, 'ModelCreate', group=50, file='cmn_locator/cmn_locator.gfbmdl', drawType='0'),
                       command(106, 'ModelDelete', group=50)], 7)
    model = [s for s in move['steps'] if s['do'] == 'model']
    assert [(s['at'], s['to'], s['handle']) for s in model] == [(9, 106, 50)]
    assert made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'model_delete'}
        assert made.lacks(move, {}, {}) == ['step model_delete']
    finally:
        made.lg_particles.ON = on


def test_the_order_of_a_bodys_turns_says_nothing_where_it_turns_about_one_axis_alone():
    order = command(0, 'PokemonRotateOrder', rotOrder='3', trgPoke='0')
    turn = lambda at, scale: command(at, 'PokemonRotate', end=at + 7, relative='1', scale=scale, trg='0')
    move = bd.convert([order, turn(10, '0.000000,0.000000,-10.000000'), turn(20, '0.000000,0.000000,20.000000')], 7)
    assert made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'one_axis_order'}
        assert made.lacks(move, {}, {}) == ['unread PokemonRotateOrder']
    finally:
        made.lg_particles.ON = on
    two = bd.convert([order, turn(10, '0.000000,0.000000,-10.000000'), turn(20, '30.000000,0.000000,0.000000')], 7)
    assert made.lacks(two, {}, {}) == ['unread PokemonRotateOrder']      # two axes: which is turned first is not read


def test_a_colour_change_of_one_particle_set_fades_that_set_alone():
    move = bd.convert([command(82, 'ParticleColorChange', group=10, end=90, col='0.000000,0.000000,0.000000', alpha='0.000000', reset='0', move='0')], 7)
    assert [(s['do'], s['handle'], s['alpha'], s['reset']) for s in move['steps']] == [('particle_colour', 10, 0, 0)]
    assert made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'particle_colour'}
        assert made.lacks(move, {}, {}) == ['step particle_colour']
    finally:
        made.lg_particles.ON = on


def test_the_other_sides_trainer_can_be_put_out_of_sight_alone():
    move = bd.convert([command(21, 'TrainerDispOther', isDisp='0'), command(60, 'TrainerDispOther', isDisp='1')], 7)
    assert [(s['do'], s['visible']) for s in move['steps']] == [('trainers_other', 0), ('trainers_other', 1)]
    assert made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'trainers_other'}
        assert made.lacks(move, {}, {}) == ['step trainers_other']
    finally:
        made.lg_particles.ON = on


def test_a_motion_config_neither_game_holds_holds_no_move_back_and_can_be_switched_off():
    move = bd.convert([command(32, 'PokemonSetAnimationConfig', trg='0', cfgfile='a.gfbanmcfg', pakfile='a.gfpak')], 291)
    assert [u['code'] for u in move['unread']] == ['PokemonSetAnimationConfig']
    assert made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'animation_config'}
        assert made.lacks(move, {}, {}) == ['unread PokemonSetAnimationConfig']
    finally:
        made.lg_particles.ON = on


def test_every_pokemons_reset_by_brilliant_diamonds_name_is_read_and_can_be_switched_off():
    move = bd.convert([command(97, 'DprPokemonMoveResetAll', place='0')], 237)
    assert [(s['do'], s['at']) for s in move['steps']] == [('move_back_all', 97)] and move['unread'] == []
    on = bd.lg_particles.ON
    try:
        bd.lg_particles.ON = on - {'move_reset_all'}
        assert [u['code'] for u in bd.convert([command(97, 'DprPokemonMoveResetAll', place='0')], 237)['unread']] == ['DprPokemonMoveResetAll']
    finally:
        bd.lg_particles.ON = on


def test_the_battles_fog_is_put_out_of_sight_and_back_by_its_command_and_can_be_switched_off():
    move = bd.convert([command(33, 'EffFogFlg', visible='0', isReset='0', subCamera='1'),
                       command(39, 'EffFogFlg', visible='0', isReset='1', subCamera='0')], 248)
    assert [(s['do'], s['at'], s['visible'], s['reset'], s['sub_camera']) for s in move['steps']] == [('field_fog', 33, 0, 0, 1), ('field_fog', 39, 0, 1, 0)]
    assert move['unread'] == [] and form.check(move) == [] and made.lacks(move, {}, {}) == []
    on = made.lg_particles.ON
    try:
        made.lg_particles.ON = on - {'field_fog'}
        assert made.lacks(move, {}, {}) == ['step field_fog']
    finally:
        made.lg_particles.ON = on


def test_a_keyword_the_shader_holds_no_variant_of_asks_nothing_and_can_be_switched_off(monkeypatch):
    """WHIRLPOOL's and HYDRO CANNON's materials say `_COMBINER_ZOFFSET_WATER_ALPHA`; no variant of the game's shader has it, so it
    changes nothing on screen: the emitter is drawn as any other and holds its move for nothing."""
    from moves import bd_particles, lg_particles
    words = {'_COMBINER_ZOFFSET_WATER_ALPHA'}
    assert bd_particles.unknown_keywords(words) == set() and bd_particles.combiner_of({'_keywords': words}) is None
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'no_variant'})
    assert bd_particles.unknown_keywords(words) == {'combiner zoffset_water_alpha'}
    assert bd_particles.combiner_of({'_keywords': words}) == 'zoffset_water_alpha'


def test_a_lit_materials_first_keys_say_how_its_two_light_tables_are_read(monkeypatch):
    """SPIKES, ROLLOUT, AROMATHERAPY: `_COMBINER_LIGHTPARAM01` on a mesh reads Texture1 `x` further on and adds `y` of Texture2
    (key `_CombinerAnim0_0`, the same numbers as Let's Go's twins' block at 0x680); keys that differ over the life are not read."""
    from moves import bd_particles, lg_particles
    floats = {'_keywords': {'_COMBINER_LIGHTPARAM01'}, '_dissolve_keys': [(0.3, 0.19, 0.0, 0.0), (0.3, 0.19, 0.0, 1.0)]}
    e, unread = {'draw': 'mesh', 'colour': [[0, 1, 0, 0]], 'combine': 'mix'}, {'combiner lightparam01'}
    bd_particles.light_bd(e, floats, unread, {'colour_2': [[0, 0, 1, 0]]})
    assert e['lit'] == [0.3, 0.19] and e['colour_2'] == [[0, 0, 1, 0]] and unread == set()
    for over in ({'draw': 'billboard'}, {'draw': 'mesh', 'differs': True}):
        keys = [(0.3, 0.19, 0, 0), (0.5, 0.19, 0, 1)] if over.pop('differs', False) else floats['_dissolve_keys']
        e, unread = dict(over), {'combiner lightparam01'}
        bd_particles.light_bd(e, dict(floats, _dissolve_keys=keys), unread, {})
        assert 'lit' not in e and unread == {'combiner lightparam01'}
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'light_bd'})
    e, unread = {'draw': 'mesh'}, {'combiner lightparam01'}
    bd_particles.light_bd(e, floats, unread, {})
    assert 'lit' not in e and unread == {'combiner lightparam01'}


def test_the_two_tables_make_the_one_light_picture_and_a_table_not_bound_is_white(tmp_path):
    from PIL import Image
    from moves import made
    ramp = Image.new('RGBA', (256, 1))
    ramp.putdata([(x, x, x, 255) for x in range(256)])
    got = made.bd_light(({'image': ramp, 'wrap': 'clamp', 'name': 'ramp'}, None), [0.0, 0.2], str(tmp_path))
    with Image.open(str(tmp_path / got['file'])) as img:
        assert img.getpixel((0, 0)) == (0, 51, 0) and img.getpixel((255, 0)) == (255, 51, 0)
    both = made.bd_light((None, None), [0.0, 1.0], str(tmp_path))
    with Image.open(str(tmp_path / both['file'])) as img:
        assert img.getpixel((0, 0)) == (255, 255, 0)


def test_a_second_table_that_is_a_picture_of_its_own_holds_the_emitter():
    """ROCK SMASH's and ROCK BLAST's second table is no ramp: whether the light or the mesh's places read it is not decided."""
    from PIL import Image
    from moves import bd_particles
    ramp = {'image': Image.new('RGBA', (256, 8)), 'wrap': 'clamp', 'name': 'a'}
    own = {'image': Image.new('RGBA', (32, 32)), 'wrap': 'mirror', 'name': 'b'}
    assert [bd_particles.picture_second(t) for t in ((ramp, ramp), (ramp, None), (None, None), (ramp, own))] == [False, False, False, True]


def test_every_picture_switched_on_for_the_sphere_map_is_said(monkeypatch):
    """`_SPHEREMAPENABLED_TEX0_ON` on a mesh: the player places the first picture by the surface. A card, or a sphere map on another
    slot, is not read; the switch takes it back."""
    from moves import bd_particles, lg_particles
    floats = {'_keywords': ['_SPHEREMAPENABLED_TEX0_ON']}
    said = 'keyword spheremapenabled_tex0_on'
    e, unread = {'draw': 'mesh'}, {said}
    bd_particles.sphere(e, floats, unread)
    assert e['sphere'] == [0] and unread == set()
    card, unread = {}, {said}
    bd_particles.sphere(card, floats, unread)
    assert card['sphere'] == [0] and unread == set()       # a card is a flat mesh: read by its own face (a reading)
    words = {'_keywords': ['_SPHEREMAPENABLED_TEX0_ON', '_SPHEREMAPENABLED_TEX1_ON', '_SPHEREMAPENABLED_TEX2_ON']}
    three, unread = {'draw': 'mesh'}, {'keyword spheremapenabled_tex%d_on' % k for k in (0, 1, 2)}
    bd_particles.sphere(three, words, unread)
    assert three['sphere'] == [0, 1, 2] and unread == set()       # each picture switched on is read so, on its own
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'sphere'})
    e, unread = {'draw': 'mesh'}, {said}
    bd_particles.sphere(e, floats, unread)
    assert 'sphere' not in e and unread == {said}


def test_a_further_picture_on_the_sphere_map_is_held_apart_and_joined_by_its_own_blends():
    """STEEL WING's mirror sheen lies on the sphere map and is taken away from the first picture: it is not joined into it,
    since the two are read at different places. It is the second picture the player samples, joined as the material says."""
    from moves import bd_particles, made
    floats = {'_keywords': ['_SPHEREMAPENABLED_TEX1_ON'], '_MultiTextureMode': 2.0, '_ColorTexture1BlendType': 2.0}
    e, unread = {'draw': 'mesh'}, {'keyword spheremapenabled_tex1_on'}
    bd_particles.sphere(e, floats, unread)
    assert e['sphere'] == [1] and unread == set()
    assert bd_particles.sphere_apart(floats) == 1
    assert bd_particles.sphere_apart({'_keywords': ['_SPHEREMAPENABLED_TEX0_ON']}) is None
    assert bd_particles.multiplied(floats, bd_particles.sphere_apart(floats)) == []
    assert made.bd_second('made/pictures/bd-x.png', 2, 0) == {'file': 'made/pictures/bd-x.png', 'across': 1, 'down': 1, 'frames': 1, 'colour_join': 'subtract'}


def test_the_ice_combiners_second_picture_is_held_apart_on_a_card_as_on_a_mesh():
    """The ice combiner adds its second picture by itself, so it is never joined into the first, whatever draws it."""
    from moves import bd_particles
    assert bd_particles.apart_slot({'_keywords': ['_COMBINER_ICE01']}) == 1
    assert bd_particles.apart_slot({'_keywords': ['_SPHEREMAPENABLED_TEX1_ON']}) == 1
    assert bd_particles.apart_slot({'_keywords': ['_SPHEREMAPENABLED_TEX0_ON']}) is None


def test_two_pictures_on_the_sphere_map_are_both_held_apart():
    from moves import bd_particles
    floats = {'_keywords': ['_SPHEREMAPENABLED_TEX1_ON', '_SPHEREMAPENABLED_TEX2_ON'], '_MultiTextureMode': 6.0}
    assert (bd_particles.apart_slot(floats), bd_particles.apart_second(floats)) == (1, 2)
    assert bd_particles.multiplied(floats, (1, 2)) == []
    one = {'_keywords': ['_SPHEREMAPENABLED_TEX2_ON'], '_MultiTextureMode': 6.0}
    assert (bd_particles.apart_slot(one), bd_particles.apart_second(one)) == (2, None)
    assert bd_particles.apart_second({'_keywords': ['_COMBINER_ICE01']}) is None


def test_an_object_switched_off_in_its_file_or_under_one_that_is_holds_no_emitter_that_plays():
    """The sandstorm's second sheet (`sand2`) is switched off in the file, and 24 moves hold such objects: Unity draws neither
    them nor what hangs under them."""
    from moves import bd_particles

    class Held:
        def __init__(self, path_id, tree):
            self.path_id, self.tree = path_id, tree

    class Files:
        def __init__(self, **kinds):
            self.kinds = kinds

        def of_type(self, kind):
            return self.kinds[kind]

        def typetree(self, o):
            return o.tree

    def thing(go, on):
        return Held(go, {'m_Name': str(go), 'm_IsActive': on})

    def place(path_id, go, father):
        return Held(path_id, {'m_GameObject': {'m_PathID': go}, 'm_Father': {'m_PathID': father}})

    # 1 (on) holds 2 (off), which holds 3 (on); 4 (on) hangs under 1
    files = Files(GameObject=[thing(1, True), thing(2, False), thing(3, True), thing(4, True)],
                  Transform=[place(11, 1, 0), place(12, 2, 11), place(13, 3, 12), place(14, 4, 11)])
    assert bd_particles.switched_off(files) == {2, 3}


def test_the_four_weathers_standing_effects_are_written_for_the_player():
    """Brilliant Diamond stands one looping effect in the field for each weather. They are written as the world's effects are
    (effects.json's form), by the weather's name; an emitter with something we cannot draw bears nothing and keeps its place
    (another is born of emitters by their place); a weather whose file the game does not hold is left out."""
    import json
    import os
    import tempfile
    from PIL import Image
    from moves import made
    asked = []

    def system(stem, images):
        asked.append(stem)
        if stem == 'et004_sunny01':
            raise FileNotFoundError(stem)
        images['drop'] = Image.new('RGBA', (4, 4), (255, 255, 255, 255))
        one = {'name': 'drop', 'count': 1.0, 'life': 30, 'texture': 'drop'}
        return [dict(one), dict(one, name='ice', unread=['combiner ice01'])]

    with tempfile.TemporaryDirectory() as tmp:
        done = made.make_weather(system, tmp)
        with open(os.path.join(tmp, 'weather.json'), encoding='utf-8') as f:
            out = json.load(f)['effects']
        assert os.path.isfile(os.path.join(tmp, out['rain']['emitters'][0]['picture']['file']))
    assert asked == ['et001_rain01', 'et004_sunny01', 'et002_hail01', 'et003_sandstorm01']
    assert done == ['rain', 'hail', 'sand'] == list(out)
    drop, ice = out['rain']['emitters']
    assert drop['count'] == 1.0 and 'count' not in ice


def test_make_weather_writes_the_readers_rate():
    import json
    import os
    import tempfile
    from moves import bd_particles, made

    def system(stem, images):
        return [{'name': 'drop', 'count': 1.0, 'life': 30}]

    with tempfile.TemporaryDirectory() as tmp:
        made.make_weather(system, tmp)
        with open(os.path.join(tmp, 'weather.json'), encoding='utf-8') as f:
            assert json.load(f)['rate'] == bd_particles.RATE == 30


def test_the_reader_writes_a_systems_limit_and_prewarm():
    from moves import bd_particles
    from test_move_particles import system
    made = system(looping=True, prewarm=True)
    made['InitialModule']['maxNumParticles'] = 1000
    e = bd_particles.emitter('drop', made)
    assert (e['most'], e['prewarm']) == (1000, True)


def test_a_standing_effects_root_scale_is_laid_on_its_emitters():
    """A move's steps place its effect's root; a standing effect has no step, so its root's own scale is laid on."""
    from moves import bd_particles

    class Held:
        def __init__(self, path_id, tree):
            self.path_id, self.tree = path_id, tree

    class Files:
        def of_type(self, kind):
            def at(path_id, go, father, place, scale):
                return Held(path_id, {'m_GameObject': {'m_PathID': go}, 'm_Father': {'m_PathID': father},
                                      'm_LocalPosition': dict(zip('xyz', place)), 'm_LocalRotation': dict(zip('xyzw', (0, 0, 0, 1))),
                                      'm_LocalScale': dict(zip('xyz', scale))})
            return [at(11, 1, 0, (5, 5, 5), (2, 2, 2)), at(12, 2, 11, (0, 1, 0), (1, 1, 1))]

        def typetree(self, o):
            return o.tree

    def stood(chain):
        e = {'size': [3.0, 3.0, 3.0], 'radius': [100.0, 100.0, 100.0]}
        bd_particles.stand(e, chain)
        return e

    move = stood(bd_particles.chains(Files())[2])
    assert (move['size'], move['radius'], move['path']) == ([3.0] * 3, [100.0] * 3, [[0, 0.0, 100.0, 0.0]])
    standing = stood(bd_particles.chains(Files(), root=True)[2])
    assert (standing['size'], standing['radius'], standing['path']) == ([6.0] * 3, [200.0] * 3, [[0, 0.0, 200.0, 0.0]])


def test_the_ice_combiners_four_figures_go_to_the_player_from_a_mesh():
    """`_COMBINER_ICE01` (hail's stones) as Let's Go's twin emitters' program computes it: a rim of the second colour by how
    squarely the face is to the eye (a smooth step between the two `_FresnelAlphaRef` numbers, to the power of the first key,
    times the second key), over the two colours mixed by the first picture, plus the second picture. Keys that settle at the
    start of the life are read as held. A card faces the eye: where the rim is nothing there, the card is drawn with no rim
    (a reading); a card that would show a rim, or keys that change later in the life, are held."""
    from moves import bd_particles, lg_particles
    floats = {'_keywords': ['_COMBINER_ICE01'], '_fresnel': [1.0, 0.0], '_dissolve_keys': [(2.0, 1.0, 2.0, 0.0)] * 8}
    e, unread = {'draw': 'mesh'}, {'combiner ice01'}
    bd_particles.ice(e, floats, unread)
    assert e['ice'] == [1.0, 0.0, 2.0, 1.0] and unread == set()
    settling = dict(floats, _dissolve_keys=[(1.0, 1.0, 2.0, 0.0)] * 2 + [(2.0, 1.0, 2.0, 0.0)] * 6)
    e, unread = {'draw': 'mesh'}, {'combiner ice01'}
    bd_particles.ice(e, settling, unread)
    assert e['ice'] == [1.0, 0.0, 2.0, 1.0] and unread == set()
    e, unread = {}, {'combiner ice01'}
    bd_particles.ice(e, floats, unread)
    assert e['ice'] == [1.0, 0.0, 2.0, 0.0] and unread == set()
    moving = dict(floats, _dissolve_keys=[(2.0, 1.0, 0.0, 0.0)] * 7 + [(3.0, 1.0, 0.0, 0.5)])
    for held, words in (({}, dict(floats, _fresnel=[0.0, 1.0])), ({'draw': 'mesh'}, moving)):
        unread = {'combiner ice01'}
        bd_particles.ice(held, words, unread)
        assert 'ice' not in held and unread == {'combiner ice01'}
    assert 'ice01' in lg_particles.ON


def test_a_weathers_stretched_sheet_is_laid_as_its_own_grid_says():
    """The sun's shafts hold one cell of a sheet two across and three down (`sun`, stretched; no other emitter lays that
    picture): the tiles are Unity's own, in the picture's space, so the grid is taken as the emitter says it."""
    import json
    import os
    import tempfile
    from PIL import Image
    from moves import lg_particles, made

    def system(stem, images):
        if stem != 'et004_sunny01':
            raise FileNotFoundError(stem)
        images['shaft'] = Image.new('RGBA', (8, 6), (255, 255, 255, 255))
        return [{'name': 'sun', 'count': 1.0, 'life': 180, 'draw': 'stretched', 'texture': 'shaft', 'sheet': [2, 3], 'play': 'random',
                 'grid_of': ['shaft', 2, 3], 'unread': ['sheet grid', 'soft particle']}]

    assert 'own_grid' in lg_particles.ON
    with tempfile.TemporaryDirectory() as tmp:
        assert made.make_weather(system, tmp) == ['sun']
        with open(os.path.join(tmp, 'weather.json'), encoding='utf-8') as f:
            sun = json.load(f)['effects']['sun']['emitters'][0]
    assert sun['count'] == 1.0 and (sun['picture']['across'], sun['picture']['down']) == (2, 3)
    assert 'grid_of' not in sun and sun['unread'] == ['soft particle']


def test_the_weathers_start_and_end_sequences_are_made_with_their_weather_step():
    """et000 to et004: the backdrop darkens, `SpecialChangeWeather` says at its frame which weather stands from there (0: it
    ends), and each is made under its sequence's name for the player. One the game does not hold is left out."""
    import json
    import os
    import tempfile
    from moves import made

    def sequence(stem):
        if stem != 'et001':
            raise FileNotFoundError(stem)
        return [{'IsActive': 1, 'StartFrame': 20, 'EndFrame': 20, 'group': 0,
                 'Macro': {'Name': 'SpecialChangeWeather', 'Values': [{'Name': 'type', 'Values': ['2']}]}}]

    with tempfile.TemporaryDirectory() as tmp:
        assert made.make_weather_moves(sequence, tmp) == ['et001']
        with open(os.path.join(tmp, 'made', 'et001.json'), encoding='utf-8') as f:
            move = json.load(f)['move']
    assert [(s['do'], s['at'], s['weather']) for s in move['steps']] == [('weather', 20, 2)] and move['unread'] == []


def test_a_particle_sets_turn_offset_is_read_as_a_turn_of_its_own():
    move = bd.convert([command(15, 'ParticleRotateOffset', scale='-660.000000,400.000000,0.000000', relative='0', move='0')], 7)
    assert [(s['do'], s['rot']) for s in move['steps']] == [('particle_turn_offset', [-660, 400, 0])]
    assert made.lacks(move, {}, {}) == []


def test_particles_born_on_a_mesh_are_born_at_its_points_and_fly_out_along_them():
    """IRON DEFENSE, EARTHQUAKE, SURF: a shape of type 6, by its vertices (place 0): each vertex, scaled as the shape says, in our
    mirrored space, with its normal for the way out. Another placing, or a turned shape, is not read."""
    from moves import bd_particles
    shape = {'type': 6, 'placementMode': 0, 'm_Scale': {'x': 0.01, 'y': 0.02, 'z': 0.01},
             'm_Rotation': {'x': 0.0, 'y': 0.0, 'z': 0.0}}
    got = bd_particles.born_points(shape, [(100.0, 100.0, 300.0)], [(1.0, 0.0, 0.0)])
    assert got == [[-100.0, 200.0, 300.0, -1.0, 0.0, 0.0]]
    assert bd_particles.born_points(dict(shape, placementMode=1), [(1, 1, 1)], [(0, 1, 0)]) is None
    assert bd_particles.born_points(dict(shape, m_Rotation={'x': 90.0, 'y': 0.0, 'z': 0.0}), [(1, 1, 1)], [(0, 1, 0)]) is None


def test_a_circle_with_a_thickness_of_one_bears_on_its_whole_disc():
    """Unity's circle bears from the whole of it at `radiusThickness` 1 and from the rim alone at 0. Read as a rim for both,
    a rain's drops and their splashes fell on a ring far round the field and none near the middle of it."""
    from moves import bd_particles

    def shaped(thickness):
        flat = {'scalar': 1.0, 'minMaxState': 0, 'minScalar': 1.0}
        t = {'startDelay': flat, 'lengthInSec': 1.0, 'looping': True, 'moveWithTransform': 0,
             'InitialModule': {'startLifetime': flat, 'startSize': flat, 'startSpeed': flat, 'startRotation': flat,
                               'gravityModifier': {'scalar': 0.0, 'minMaxState': 0, 'minScalar': 0.0}, 'maxNumParticles': 1000},
             'EmissionModule': {'enabled': True, 'rateOverTime': flat, 'm_Bursts': []},
             'ShapeModule': {'enabled': True, 'type': 10, 'radius': {'value': 15.0}, 'm_Scale': {'x': 1.0, 'y': 1.0, 'z': 1.0},
                             'radiusThickness': thickness, 'arc': {'value': 360.0}}}
        return bd_particles.emitter('drop', t)['shape']

    assert shaped(1.0) == 'disc'
    assert shaped(0.0) == 'circle'


def test_the_whole_backgrounds_switch_is_the_background_and_the_cameras_ground_word_shows_nothing():
    """DRAGON RUSH and HEAVY SLAM hide the background by the first word; HAMMER ARM and PRECIPICE BLADES were held by the second."""
    from moves import bd, lg_particles, made

    def command(name, **values):
        return {'IsActive': True, 'StartFrame': 39, 'EndFrame': 39, 'group': 1, 'Macro': {'Name': name, 'Values': [{'Name': k, 'Values': [v]} for k, v in values.items()]}}
    move = bd.convert([command('DispEffectDispBackGroundAll', isDisp='0', trg='0')], 407)
    assert [(s['do'], s['visible']) for s in move['steps']] == [('background', 0)] and not move.get('unread')
    assert made.NOTHING_READ['CameraCheckGroundFlg'] in lg_particles.ON


def test_a_scale_of_the_waists_node_is_the_whole_pokemons():
    from moves import bd

    def command(node):
        values = {'node': node, 'trg': '0', 'scale': '0.1'}
        return {'IsActive': True, 'StartFrame': 13, 'EndFrame': 17, 'group': 1, 'Macro': {'Name': 'PokemonScaleNode', 'Values': [{'Name': k, 'Values': [v] if k != 'scale' else [v] * 3} for k, v in values.items()]}}
    move = bd.convert([command('15')], 528)
    assert [(s['do'], s['who'], s['scale']) for s in move['steps']] == [('scale', 0, [0.1, 0.1, 0.1])] and not move.get('unread')


def test_a_change_of_the_near_plane_alone_is_nothing():
    near = command(36, 'CameraNearFarFovSet', enableElem='1,0,0', near='0.001', far='10000', fov='0', relative='0')
    assert bd.convert([near], 7)['unread'] == []
    lens = command(36, 'CameraNearFarFovSet', enableElem='0,0,1', near='0.3', far='10000', fov='20', relative='0')
    assert bd.convert([lens], 7)['unread'], "one that sets the lens's angle is not read yet"


def test_a_nodes_scale_is_the_pokemons_and_a_special_moves_reset_shows_nothing():
    """GRAVITY, GYRO BALL and WILD CHARGE were held by the one word, CHARGE BEAM, FINAL GAMBIT and PSYSTRIKE by the other."""
    from moves import bd

    def command(name, **values):
        return {'IsActive': True, 'StartFrame': 9, 'EndFrame': 24, 'group': 1, 'Macro': {'Name': name},
                'Values': [{'Name': k, 'Value': v} for k, v in values.items()]}
    real = bd._values
    bd._values = lambda c: {v['Name']: v['Value'] for v in c['Values']}
    try:
        move = bd.convert([command('PokemonScaleNode', node=['0'], trg=['1'], scale=['1.0', '0.6', '1.0'], relative=['0'], move=['7']),
                           command('PokemonSpMoveReset', trg=['1'])], 356)
        other = bd.convert([command('PokemonScaleNode', node=['3'], trg=['1'], scale=['1.0', '0.6', '1.0'])], 356)
    finally:
        bd._values = real
    assert [(s['do'], s['who'], s['scale']) for s in move['steps']] == [('scale', 1, [1.0, 0.6, 1.0])] and not move.get('unread')
    assert not other['steps'] and other['unread']


def test_a_pokemons_light_turned_for_a_while_holds_no_move_back():
    move = bd.convert([command(2, 'EffPokeLightDirection', dir='0,1,0', trg='0', type='2'), command(17, 'PokemonAttackMotion', motion='41', trg='0')], 326)
    assert [s['do'] for s in move['steps']] == ['attack_motion'] and not move.get('unread')


def test_one_pokemons_reset_by_brilliant_diamonds_name_is_read():
    """ROCK CLIMB's `DprPokemonMoveReset` (place 0): the one Pokemon back where it stands, as the reset of every Pokemon by the
    same name is read."""
    move = bd.convert([command(55, 'DprPokemonMoveReset', trg='0', place='0')], 431)
    assert [(s['do'], s['at'], s.get('who')) for s in move['steps']] == [('move_back', 55, 0)] and move['unread'] == []
    on = bd.lg_particles.ON
    try:
        bd.lg_particles.ON = on - {'move_reset_all'}
        assert [u['code'] for u in bd.convert([command(55, 'DprPokemonMoveReset', trg='0', place='0')], 431)['unread']] == ['DprPokemonMoveReset']
    finally:
        bd.lg_particles.ON = on


def test_a_turn_to_face_runs_by_the_ease_its_command_names():
    turn = command(5, 'PokemonRotatePoke', end=16, trgPoke='0', dirPoke='1', move='6')
    special = command(5, 'PokemonRotateSpecialPos', end=16, trg='0', pos='1', move='3')
    assert [s.get('ease') for s in bd.convert([turn], 177)['steps']] == [6]
    assert [s.get('ease') for s in bd.convert([special], 181)['steps']] == [3]


def test_a_move_to_names_the_axes_it_goes_along():
    values = dict(moveTrg='0', posTrg='1', node='0', ofs='0,0,0', rate='100', move='8')
    part = command(5, 'PokemonMoveRelativePoke', end=16, enableElem='0,1,0', **values)
    whole = command(5, 'PokemonMoveRelativePoke', end=16, enableElem='1,1,1', **values)
    assert [s.get('axes') for s in bd.convert([part, whole], 34)['steps']] == [[0.0, 1.0, 0.0], None]


def test_a_particle_place_names_the_axes_it_takes():
    values = dict(trg='1', node='0', pos='0,0,0', rate='100', move='0')
    part = command(42, 'ParticleMoveRelativePoke', end=42, enableElem='1,0,1', **values)
    whole = command(42, 'ParticleMoveRelativePoke', end=42, enableElem='1,1,1', **values)
    assert [s.get('axes') for s in bd.convert([part, whole], 414)['steps']] == [[1.0, 0.0, 1.0], None]


def test_a_voice_asked_as_a_pokemons_own_is_played_as_its_cry():
    steps = bd.convert([command(13, 'Sound3DPlayPokeVoice', trg='0', playType='2', voiceName='00')], 304)['steps']
    assert [(s['at'], s['do'], s['who']) for s in steps] == [(13, 'cry', 0)]


def test_a_numbered_arenas_own_floor_is_no_part_of_the_move():
    """MUDDY WATER's group lays the floor of arenas 15, 16 and 21 (planks, with mirrors) over the hidden background; on any other arena
    the real game shows plain water over its own ground, with its background and no tint (lookup 53)."""
    block = []
    for floor in ('g015', 'g016', 'g021'):
        block += [command(2, 'EffDispBg', group=50, isDisp='0'),
                  command(1, 'ParticleCreate', group=50, end=144, file='cmn/ef_b_bg_cmn_%s_floor.ptcl' % floor),
                  command(144, 'EffDispBg', group=50, isDisp='1'),
                  command(2, 'EffSpBackColSet', group=50, col='0.1,0,0', alpha='0.7')]
    move = bd.convert(block + [command(1, 'ParticleCreate', group=12, end=47, file='ew330_base_wave01.ptcl')], 330)
    assert [(s['do'], s['file']) for s in move['steps']] == [('particle', 'ew330_base_wave01.ptcl')]
