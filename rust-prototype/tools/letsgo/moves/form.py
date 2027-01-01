"""The move form (FORM.md) and the one table both readers go by: a step's kind, Let's Go's opcode and the words that hold each value,
Brilliant Diamond's command and the name of each value. The words were set against Brilliant Diamond's named values over the moves
both games have; `likely` marks an opcode whose name is the best one and not a sure one."""
import collections

RATES = {'letsgo': 60, 'bdsp': 30}                      # frames a second

# field kinds: 'i' a whole number, 'f' a number, '3' three numbers. Each field: (name, kind, Let's Go's first word, BD's value name).
# A field with no word (None) is not found in Let's Go's record; one with no value name is not BD's.
Kind = collections.namedtuple('Kind', 'do op command likely fields')


def K(do, op, command, fields, likely=False):
    return Kind(do, op, command, likely, fields)


def who(word=0, value='trg'):
    return ('who', 'i', word, value)


def ease(word):
    return ('ease', 'i', word, 'move')


def moved(value, word=0):
    return [(value, '3', word, value), ('relative', 'i', 3, 'relative'), ease(4)]


def scaled():
    return [('scale', '3', 0, 'scale'), ('relative', 'i', 3, 'relative'), ease(4)]


def turned():
    return [('rot', '3', 0, 'scale'), ('relative', 'i', 3, 'relative'), ease(4)]        # BD calls a turn's angles `scale`


def shaken(at=0):
    return [(n, 'f', at + i, n) for i, n in enumerate(('srate', 'erate', 'sdec', 'edec'))] + [('axis', 'i', at + 4, 'axis')]


def placed():
    return [who(0), ('node', 'i', 1, 'node'), ('pos', '3', 2, 'pos'), ('rate', 'i', 5, 'rate'), ('by_size', 'i', 7, None), ease(11), ('axes', '3', 12, 'enableElem')]


KINDS = [
    K('attack_motion', 0x14, 'PokemonAttackMotion', [who(), ('motion', 'i', 1, 'motion')]),
    K('motion', 0x10, 'PokemonMotion', [who(), ('motion', 'i', 1, 'motion')]),
    K('motion_speed', 0x15, 'PokemonSetMotionSpeed', [who(), ('speed', 'f', 1, 'speed')], True),
    K('move_to', 0x03, 'PokemonMoveRelativePoke', [who(0, 'moveTrg'), ('toward', 'i', 1, 'posTrg'), ('node', 'i', 2, 'node'),
                                                  ('offset', '3', 3, 'ofs'), ('rate', 'i', 6, 'rate'), ease(11),
                                                  ('axes', '3', 12, 'enableElem')]),
    K('move_pos', 0x02, 'PokemonMovePosition', [who(), ('pos', '3', 1, 'pos'), ('relative', 'i', 4, 'relative'), ease(7)]),
    K('move_back', 0x05, 'PokemonMoveReset', [who(), ease(1)]),
    K('move_back_all', 0x06, 'PokemonMoveResetAll', [ease(0)], True),
    K('turn_to', 0x09, 'PokemonRotatePoke', [who(0, 'trgPoke'), ('toward', 'i', 1, 'dirPoke'), ease(4)]),
    K('turn', 0x08, 'PokemonRotate', [who(), ('rot', '3', 1, 'scale'), ('relative', 'i', 4, 'relative'), ease(6)]),
    K('turn_special', 0x0a, 'PokemonRotateSpecialPos', [who(0, 'trgPoke'), ('spot', 'i', 1, 'pos'), ease(None)], True),   # spot 1: the other side's middle (a reading)
    K('scale', 0x07, 'PokemonScale', [who(), ('scale', '3', 1, 'scale'), ('relative', 'i', 4, 'relative'), ease(5)]),
    K('shake', 0x1c, 'PokemonSpMoveShake', [who()] + shaken(1)),
    K('visible', 0x0c, 'PokemonVisible', [who(), ('visible', 'i', 1, 'visible')]),
    K('visible_others', 0x0d, 'PokemonVisibleOther', [('visible', 'i', 0, 'visible')]),
    K('visible_all', 0x0e, 'PokemonVisibleAll', [('visible', 'i', 0, 'visible')], True),
    K('shadow_visible', 0x0f, 'PokemonVisibleShadow', [who(), ('visible', 'i', 1, 'visible')], True),
    K('float', 0x1e, 'PokemonSetEnableFloat', [who(), ('on', 'i', 1, 'enable')]),
    K('tint', 0x18, 'PokemonShaderCol', [who(), ('colour_from', '3', 1, 'start_col'), ('power_from', 'f', 4, 'start_pow'),
                                        ('colour_to', '3', 5, 'end_col'), ('power_to', 'f', 8, 'end_pow')]),
    K('knock_back', 0x80, 'HitBack', [who()]),
    K('gauge', 0x7c, 'GaugeDisp', [who(), ('visible', 'i', 1, 'visible')]),
    K('gauges', 0x7d, 'GaugeDispAll', [('visible', 'i', 0, 'visible')], True),
    K('damage', 0x7e, 'GaugeDamage', [who()]),
    # The trainer of the side that is not the user's (Brilliant Diamond's alone).
    K('trainers_other', None, 'TrainerDispOther', [('visible', 'i', None, 'isDisp')]),
    # One trainer by its number, then seen or not (Let's Go's, a reading: its twin TrainerDisp holds the same words).
    K('trainer_seen', 0xa6, None, [('trainer', 'i', 0, 'trainer'), ('visible', 'i', 1, 'isDisp')], True),
    # The scene's distance fog, out of sight or as the scene has it again (the second camera's word is kept, not acted on).
    K('field_fog', None, 'EffFogFlg', [('visible', 'i', None, 'visible'), ('reset', 'i', None, 'isReset'), ('sub_camera', 'i', None, 'subCamera')]),
    K('trainers', 0xa7, 'TrainerDispAll', [('visible', 'i', 0, 'isDisp')], True),
    K('camera_to', 0x24, 'CameraMoveRelativePoke', [who(0, 'poke'), ('node', 'i', 1, 'node'), ('pos', '3', 2, 'pos'), ('look', '3', 5, 'trg'),
                                                   ('fov', 'f', 8, 'fov'), ('rate', 'i', 9, 'rate'), ease(14),
                                                   ('by_size', 'i', 11, None)], True),
    K('camera_pos', 0x23, 'CameraMovePosition', [('pos', '3', 0, 'pos'), ('look', '3', 3, 'trg'), ('fov', 'f', 6, 'fov'), ease(7),
                                                ('relative', 'i', 8, 'relative')], True),
    K('camera_reset', 0x26, 'CameraReset', [ease(0)], True),
    # The camera keeps its place and turns to look at a Pokemon (a reading from one clip of the command's family: neither game has an amount).
    K('camera_look_at', 0x29, 'CameraRotatePosPoke', [who(0, 'posTrg'), ease(1)], True),
    # The camera measured from a standing spot: 0 the user's place, 1 the target's, 2 the middle (both games' words agree).
    K('camera_spot', 0x25, 'CameraMoveSpecialPos', [('spot', 'i', 0, 'posTrg'), ('pos', '3', 1, 'pos'), ('look', '3', 4, 'trg'),
                                                   ('fov', 'f', 7, 'fov'), ease(10)], True),
    # Brilliant Diamond's turns of the camera: about its own place toward the target (degrees; a reading), and round what it looks at.
    K('camera_pan', None, 'CameraRotatePos', [('angle', 'f', None, 'angle'), ease(None)]),
    K('camera_orbit', None, 'CameraRotateTrg', [('angle', 'f', None, 'angle'), ease(None)]),
    K('camera_shake', 0x2a, 'CameraShake', [('srate', 'f', 0, 'srate'), ('erate', 'f', 1, 'erate'), ('dec', 'f', 2, 'dec'),
                                           ('axis', 'i', 3, 'axis'), who(5, 'trg')], True),
    K('camera_twist', 0x2b, 'CameraTwist', [('twist', 'f', 0, 'twist')], True),
    K('screen_colour', 0x83, 'EffSpBackColSet', [('colour', '3', 0, 'col'), ('alpha', 'f', 3, 'alpha')]),
    K('screen_colour_on', 0x82, 'EffSpBackColFlg', [('visible', 'i', 0, 'visible')]),
    K('fade_in', 0x85, 'EffSpFadeIn', [('type', 'i', 0, 'type')], True),
    K('fade_out', 0x86, 'EffSpFadeOut', [('colour', '3', 0, 'col'), ('alpha', 'f', 3, 'alpha')], True),
    K('background', 0x84, 'EffDispBg', [('visible', 'i', 0, 'isDisp')], True),
    K('particle', 0x36, 'ParticleCreate', [('draw_type', 'i', 66, 'drawType')]),     # 1: on the screen (FORM.md)
    K('particle_place', 0x3a, 'ParticleMoveRelativePoke', placed()),
    K('particle_stop', 0x37, 'ParticleStop', [], True),                   # a reading for Let's Go: no words; on the track of a running particle
    K('particle_move', 0x39, 'ParticleMovePosition', moved('pos')),       # Let's Go's opcode by its layout (that of 0x50)
    K('particle_scale', 0x3e, 'ParticleScale', scaled()),
    K('particle_turn', 0x3f, 'ParticleRotate', turned()),
    K('particle_turn_to', 0x40, 'ParticleRotatePoke', [('toward', 'i', 0, 'dirPoke')]),
    # A set's turn kept apart from its turn and added to it (Brilliant Diamond's; a reading of its name, by its fields).
    K('particle_turn_offset', None, 'ParticleRotateOffset', turned()),
    # The ball's light (ee610, ee620): the beam stretched to reach a node (Brilliant Diamond's `ParticleLengthScale`, LIKELY by
    # that twin), a particle put at or sent to a trainer's joint (Let's Go's own, a reading) and that trainer, unseen, placed
    # from the Pokemon. `particle_to_point` is what the event maker makes of the last two (moves/events.py).
    K('particle_length', 0x43, 'ParticleLengthScale', [who(0, 'trg'), ('node', 'i', 1, 'node'), ('base', 'f', 2, 'baseLen')], True),
    K('particle_to_joint', 0x3d, 'ParticleMoveToTrainerJoint', [('trainer', 'i', 0, 'trainer'), ('frames', 'i', 14, 'frames')], True),
    K('trainer_place', 0xa2, 'TrainerMoveRelativePoke', [('trainer', 'i', 0, 'trainer'), who(1, 'trg'), ('node', 'i', 2, 'node'),
                                                       ('pos', '3', 3, 'pos'), ('rate', 'i', 6, 'rate')], True),
    # Brilliant Diamond's lens command (a reading): the particle of its group stands before the camera (FORM.md).
    K('stencil', None, 'EffStencilBufferEnable', [('on', 'i', None, None)]),      # screen cards behind the Pokemon while on
    K('particle_spot', None, 'ParticleMoveSpecialPos', [('spot', 'i', None, 'pos'), ('pos', '3', None, 'ofs'), ease(None)]),
    # A clip by its slot in the model's own animation player (5 ba20_buturi01, 8 ba21_tokusyu01).
    K('clip_slot', None, 'DprPokemonMotionIndex', [who(), ('index', 'i', None, 'index'), ('clip_start', 'f', None, 'startTime'),
                                                   ('clip_frames', 'f', None, 'duration')]),
    K('particle_lens', None, 'ParticlCameraAutoRotate', [('length', 'f', None, 'length'), ('ofs', '3', None, 'ofs')]),
    K('particle_to_point', None, 'MadeParticleToPoint', [('point', '3', None, 'point'), ('waist', 'i', None, 'waist'),
                                                         ('frames', 'i', None, 'frames')]),
    # A reading for Let's Go: its 0x47 stands where Brilliant Diamond's same move has this (ABSORB, FLASH: the same moment).
    K('particle_auto_turn', 0x47, 'ParticleSetAutoRotate', [('on', 'i', 0, 'isEnable')], True),
    K('particle_follow', 0x45, 'ParticleFollowPoke', [('on', 'i', 0, 'isEnable'), ('whom', 'i', 1, None), ('node', 'i', 2, 'node'), ('offset', '3', 3, 'posOfs')], True),
    K('particle_shake', 0x4b, 'ParticleSpMoveShake', shaken()),
    K('particle_to_model', 0x3c, 'DprParticleMoveRelativeModel', [('model', 'i', 0, 'grpNo')], True),
    K('particle_follow_model', 0x44, 'DprParticleFollowModel', [('model', 'i', 0, 'grpNo'), ('on_pos', 'i', 9, 'isPos'), ('on_turn', 'i', 10, 'isRot'),
                                                                ('on_scale', 'i', 11, 'isScl'), ('offset', '3', 12, 'pos'), ('turn', '3', 15, 'rot')], True),
    # A model that goes with another (ASSURANCE's hands with a point that is not drawn), and one sent to another's place
    # (GRASS KNOT's grass).
    K('model_follow_model', None, 'DprModelFollowModel', [('model', 'i', 0, 'grpNo'), ('on_pos', 'i', 9, 'isPos'), ('on_turn', 'i', 10, 'isRot'),
                                                         ('on_scale', 'i', 11, 'isScl'), ('offset', '3', 12, 'pos'), ('turn', '3', 15, 'rot')], True),
    K('model_to_model', None, 'DprModelFollowModelMove', [('model', 'i', 0, 'grpNo')], True),
    # The screen's colours turned over (THROAT CHOP). Its other figures are read only where they change nothing (bd.py).
    K('screen_correct', None, 'EffColorCorrectionSet', [('inversion', 'f', 0, 'inversion')], True),
    K('screen_correct_on', None, 'EffColorCorrectionFlg', [('visible', 'i', 0, 'visible')], True),
    # The Pokemon's voice, its cry. Let's Go's 0x74 stands in four of the five moves where Brilliant Diamond has the command (likely).
    K('cry', 0x74, 'Sound3DPlayVoice', [('who', 'i', None, 'trg')], True),
    K('model_light', 0x62, 'ModelLightDir', [('dir', '3', 1, 'dir')], True),
    K('model', 0x4d, 'ModelCreate', []),
    K('model_place', 0x51, 'ModelMoveRelativePoke', placed(), True),
    K('model_move', 0x50, 'ModelMovePosition', moved('pos')),
    K('model_scale', 0x54, 'ModelScale', scaled()),
    # A model at a standing spot, as a particle set is put at one (`particle_spot`).
    # The end of a model made in one frame: it stands until here.
    K('model_delete', None, 'ModelDelete', []),
    K('model_spot', None, 'ModelMoveSpecialPos', [('spot', 'i', None, 'pos'), ('pos', '3', None, 'ofs'), ease(None)]),
    K('model_shake', 0x6e, 'ModelSpMoveShake', shaken()),
    K('model_turn', 0x55, 'ModelRotate', turned()),
    # The twin of 0x40 by place and length, with the very values of Brilliant Diamond's command in the same moves: the model turns to
    # face that Pokemon's point; `degrees` added to the turn (a reading), `vertical`: it tips up or down to it too.
    K('model_turn_to', 0x56, 'ModelRotatePoke', [('toward', 'i', 0, 'dirPoke'), ('node', 'i', 1, 'node'), ('degrees', 'f', 2, 'ofs'),
                                                 ('vertical', 'i', 3, 'vertical'), ease(4)]),
    # The twin of 0x45 by place, length and words (no command of Brilliant Diamond's): an effect model goes with that Pokemon's point
    # while `on`; let go, it stays.
    K('model_follow', 0x5c, None, [('on', 'i', 0, None), ('who', 'i', 1, None), ('node', 'i', 2, None), ('offset', '3', 3, None)], True),
    # A Pokemon unseen from here on, also after the file ends, or seen again: what keeps FLY's and DIG's user out between their turns.
    K('away', 0xb9, 'SpecialTameVisible', [who(), ('visible', 'i', 1, 'visible')]),
    K('model_visible', 0x5a, 'ModelVisible', [('visible', 'i', 0, 'visible')], True),
    K('model_state', 0x6a, 'ModelCahngeAnimationState', [('state', 's', None, 'state')], True),
    K('model_clip', 0x67, 'DprModelAnimationPlayIndex', [('index', 'i', None, 'index')]),
    # Which animation settings a model uses (Brilliant Diamond's alone): the file's name is the model's own in all but 3 of 61.
    K('model_config', None, 'ModelSetAnimationConfig', [('file', 's', None, 'file')]),
    # The screen's feedback, the last picture kept and laid back over the new one (Brilliant Diamond's alone: no opcode). What `move`
    # (here `way`: 0 to 9) picks is not known.
    K('feedback_on', None, 'EffFeedbackEffectFlg', [('visible', 'i', None, 'enable')]),
    K('feedback', None, 'EffFeedbackEffectSet', [(n, 'f', None, v) for n, v in (('weight', 'weight'), ('zoom', 'Scale'), ('turn', 'Rotation'),
                                                ('bright', 'Brightness'), ('contrast', 'Contrast'), ('saturation', 'Saturation'),
                                                ('hue', 'Hue'))] + [('way', 'i', None, 'move')]),
    # The picture smeared out from a point: how strongly, over how many takes (`move` of it is not known).
    # Every particle of the move multiplied by a colour (Brilliant Diamond's alone).
    # One particle set multiplied by a colour (that it multiplies, as the move's whole-screen command does, is a reading).
    K('particle_colour', None, 'ParticleColorChange', [('colour', '3', None, 'col'), ('alpha', 'f', None, 'alpha'), ('reset', 'i', None, 'reset')]),
    K('tint_particles', None, 'DprParticleMultiplyColorSet', [('colour', '3', None, 'col'), ('alpha', 'f', None, 'alpha'), ('reset', 'i', None, 'reset')]),
    K('blur_on', None, 'PostEffectRadialBlurFlg', [('visible', 'i', None, 'isEnable')]),
    K('blur', None, 'PostEffectRadialBlurSet', [('pos', '3', None, 'center'), ('weight', 'f', None, 'intensity'), ('samples', 'i', None, 'numSamples')]),
    # The screen's glow (bloom): its strength and threshold from that step; `reset`: back to the game's own. Let's Go's words hold the very
    # values of Brilliant Diamond's command in the same moves (reset, luminance, threshold; its fourth, an ease, is always nothing here).
    # Brilliant Diamond's weather sequences (et000 to et004): the weather that stands from here (1 sun, 2 rain, 3 hail, 4 sand; 0 none).
    K('weather', None, 'SpecialChangeWeather', [('weather', 'i', None, 'type')]),
    K('glare', 0x8c, 'EffGlareControl', [('reset', 'i', 0, 'reset'), ('luminance', 'f', 1, 'luminance'), ('threshold', 'f', 2, 'threshold')]),
]
BY_OP = {k.op: k for k in KINDS}
BY_COMMAND = {k.command: k for k in KINDS}


def handle_of(do):
    return do.startswith('particle') or do.startswith('model')


def move(number, game, end, steps, unread):
    """A read move as FORM.md writes it. `steps` in the order read; `unread` [(code, frame)]; a step may carry `likely` (taken out
    here and counted)."""
    likely = sum(bool(s.pop('likely', False)) for s in steps)
    steps = sorted(steps, key=lambda s: s['at'])        # stable: of one frame, the file's order
    codes = {}
    for code, frame in unread:
        codes.setdefault(code, []).append(frame)
    return {'format': 1, 'move': number, 'game': game, 'rate': RATES[game], 'end': end, 'steps': steps,
            'unread': [{'code': c, 'count': len(f), 'frames': sorted(f)} for c, f in sorted(codes.items())],
            'counts': {'read': len(steps), 'likely': likely, 'unread': len(unread)}}


OTHER = ('sound', 'camera_file', 'particle_drift')                        # kinds with no row in the table


def check(made):
    """What of a read move does not hold to FORM.md, one line each."""
    out = []
    holds = {(s['do'], s.get('handle')) for s in made['steps'] if s['do'] in ('particle', 'model')}
    for n, s in enumerate(made['steps']):
        do = s['do']
        if do not in OTHER and do not in {k.do for k in KINDS}:
            out.append('step %d: no such kind: %s' % (n, do))
        elif handle_of(do) and do != 'model_light' and (do.split('_')[0], s.get('handle')) not in holds:
            out.append('step %d: %s of handle %s, which no %s of this move holds' % (n, do, s.get('handle'), do.split('_')[0]))
        elif not 0 <= s['at'] <= s['to']:
            out.append('step %d: %s runs from %s to %s' % (n, do, s['at'], s['to']))
    if [s['at'] for s in made['steps']] != sorted(s['at'] for s in made['steps']):
        out.append('the steps are not in time order')
    return out
