"""Brilliant Diamond's move sequence (Battle/btlv/waza/sequence/ew<number>) read into the move form (FORM.md). The pure half takes
the commands; load() takes them from the game's file through bdsp_unity."""
import os
import re

from . import form, lg_particles

LEFT = ('DummyLabel',)                                  # marks of the game's own tool: nothing to play
# commands of Brilliant Diamond's own whose names say which kind they are: (kind, what is added)
ALSO = {'CameraResetFieldAll': ('CameraReset', {'all': 1}), 'DprPokemonVisibleOther': ('PokemonVisibleOther', {}),
        'EffStencilBufferEnable': ('EffStencilBufferEnable', {'on': 1}), 'EffStencilBufferDisable': ('EffStencilBufferEnable', {'on': 0}),
        'TrainerDisp': ('TrainerDispAll', {}),       # one trainer's place (`trg`), taken for them all: a reading
        'DispEffectDispBackGroundAll': ('EffDispBg', {})}       # the whole background, by its name and its switch: a reading
VOICE = 'Sound3DPlayVoice'
# The floor of one numbered arena, which a move lays over it (hiding the background and tinting what is behind) in that arena alone.
# Ours is never one of them, so the whole group that lays one is left out: the real move in another arena shows its own ground, its
# background and no tint (frames of MUDDY WATER; a reading).
ARENA_FLOOR = re.compile(r'ef_b_bg_cmn_g\d+_floor\.ptcl$')
SOUND = 'Sound3DPostEvent', 'SoundPostEvent'            # kept as times only; the rest of the sound commands are the sound's set-up


def _values(command):
    return {v['Name']: v['Values'] for v in command['Macro']['Values']}


# A colour correction's figures that leave the colours as they are.
CORRECTION_AS_IT_IS = (('brightness', 1.0), ('colorBias', 0.0), ('colorScale', 1.0), ('contrast', 1.0), ('saturation', 1.0), ('sepiaTone', 0.0),
                       ('temperature', 6500.0))

def _number(sort, parts):
    if sort == 'i':
        return int(float(parts[0]))
    if sort == 'f':
        return round(float(parts[0]), 4)
    if sort == 's':
        return parts[0]
    return [round(float(p), 4) for p in parts[:3]]


def empty(commands):
    """A sequence that holds no effect: labels alone. Brilliant Diamond has such files for moves it left out."""
    return all(c['Macro']['Name'] in LEFT for c in commands if c['IsActive'])


def convert(commands, number):
    """The move of a sequence's commands, each as the file has it plus 'group' (its group's number: a particle's or model's handle)."""
    steps, unread, end, hits = [], [], 0, []
    floors = {c['group'] for c in commands if c['IsActive'] and c['Macro']['Name'] == 'ParticleCreate'
              and ARENA_FLOOR.search(_values(c)['file'][0])}
    for command in sorted((c for c in commands if c['IsActive'] and c['group'] not in floors), key=lambda c: (c['StartFrame'], c['group'])):
        name, at, to = command['Macro']['Name'], command['StartFrame'], command['EndFrame']
        end = max(end, to)
        base = {'at': at, 'to': to}
        # (the player plays a step with a `user` when that side uses the move alone: 0 the player's, 1 the foe's)
        if command.get('side'):
            base['user'] = command['side'] - 1
        values = _values(command)
        if name in SOUND:
            cue = values.get('event', [''])[0]
            # A species' own voice event stands beside the voice command at its frame: the same cry, played once. One that names
            # no event plays nothing.
            if cue and not cue.startswith('Play_PV_'):
                steps.append(dict(base, do='sound', cue=cue))
            continue
        if name == 'Sound3DPlayPokeVoice':     # HYPER VOICE's own name for the Pokemon's voice: its cry, as the other name plays it
            name = VOICE
        if name in LEFT or name.startswith('Sound') and name != VOICE:
            continue
        if name == 'SpecialChainAttakDefine':     # a chain attack's own frames of each hit; an end of 0 is no hit (a reading)
            windows = [[_number('i', values[k % i]) if k % i in values else 0 for k in ('start%d', 'end%d')] for i in range(1, 7)]
            hits = [w for w in windows if w[1] > 0]
            continue
        # A change of the lens' near plane alone, to one millimetre and back to 0.3 m around a part that comes at it: ours stands
        # at 5 cm for every shot, so there is nothing to do (a reading; the first of the three switches is the near one).
        if name == 'CameraNearFarFovSet' and values.get('enableElem') == ['1', '0', '0']:
            continue
        same, more = ALSO.get(name, (name, {}))
        if name == 'DprPokemonMoveResetAll' and 'move_reset_all' in lg_particles.ON:      # both Pokemon back, by its name
            same = 'PokemonMoveResetAll'
        if name == 'DprPokemonMoveReset' and 'move_reset_all' in lg_particles.ON:         # and one of them, by the same name
            same = 'PokemonMoveReset'
        # A scale of the model's node 0, or of 15 (the waist a hit is placed at), is taken for the whole Pokemon's (a reading:
        # GYRO BALL draws its user small while it spins, WILD CHARGE to a tenth inside its ball; another node stays unread).
        if name == 'PokemonScaleNode' and values.get('node', ['0'])[0] in ('0', '15'):
            same = 'PokemonScale'
        # The reset of the Pokemon's special moves stands beside its ordinary move reset, which puts it back: nothing of its own
        # to show (a reading).
        if name == 'PokemonSpMoveReset':
            continue
        # A Pokemon's light turned to come from above for a while (its direction, its Pokemon and a kind are all it says): ours
        # keeps its own light, so the move's effects play without it (a reading: it holds EXTRASENSORY's own back for nothing).
        if name == 'EffPokeLightDirection':
            continue
        # (a model that goes with a point of another, not its place, is not read)
        if name.startswith('DprModelFollowModel') and values.get('nodeIndex', ['0'])[0] != '0':
            unread.append((name, at))
            continue
        # (of a colour correction only the turning over is played: one that changes another colour figure is not read)
        if name == 'EffColorCorrectionSet' and any(k in values and [float(v) for v in values[k]] != [n] * len(values[k]) for k, n in CORRECTION_AS_IT_IS):
            unread.append((name, at))
            continue
        kind = form.BY_COMMAND.get(same)
        if kind is None:
            unread.append((name, at))
            continue
        base['do'] = kind.do
        if form.handle_of(kind.do):
            base['handle'] = command['group']
        if kind.do in ('particle', 'model'):
            base['file'] = values['file'][0].rsplit('/', 1)[-1]
        for field, sort, _, value in kind.fields:
            if value in values:
                base[field] = _number(sort, values[value])
        # Its point on the model, by a number that is not read; 0 is taken for the model's own place.
        if kind.do == 'particle_follow_model' and values.get('nodeIndex', ['0'])[0] != '0' and base.get('model', -1) >= 0:
            base['point_of'] = '#' + values['nodeIndex'][0]
        if base.get('turn') == [0.0] * 3:       # a follower's own turn: none is not said
            del base['turn']
        if base.get('axes') == [1.0] * 3:       # every axis: the usual, not said
            del base['axes']
        if base.get('draw_type') == 0:          # the world's, as a particle with no word is
            del base['draw_type']
        # The set is taken away whole when its step ends; any other value, and no word, and it lives out (D-2039, D-2371).
        if kind.do == 'particle' and values.get('deleteType', ['0'])[0] == '1':
            base['delete'] = 1
        if name in ALSO:
            base.update(more)
            if 'trg' in values:
                base['who'] = _number('i', values['trg'])
        steps.append(base)
    for gone in (s for s in steps if s['do'] == 'model_delete'):
        for s in steps:
            if s['do'] == 'model' and s['handle'] == gone['handle'] and s['at'] <= gone['at']:
                s['to'] = max(s['to'], gone['at'])
    move = form.move(number, 'bdsp', end, steps, unread)
    if hits:
        move['hits'] = hits
    return move


def load(romfs_file_bytes):
    """The commands of a sequence file's bytes (commands_of)."""
    import bdsp_unity
    UnityPy, _ = bdsp_unity._unitypy()
    out = []
    for o in UnityPy.load(romfs_file_bytes).objects:
        if o.type.name != 'MonoBehaviour':
            continue
        out += commands_of(o.read_typetree().get('_groupData') or [])
    return out


def commands_of(groups):
    """The commands of a sequence's groups, each with its group's number and, where the group is for one side alone, that 'side' (its
    option 1: 1 the player's, 2 the foe's; other values are not read, and such a group plays always)."""
    out = []
    for group in groups:
        side = next((o['Value'] for o in group.get('GroupOption') or () if o['Option'] == 1), 0)
        more = {'side': side} if side in (1, 2) else {}
        out += [dict(c, group=group['GrpNo'], **more) for c in group['Commands']]
    return out


def path(number):
    return os.path.join('Data', 'StreamingAssets', 'AssetAssistant', 'Battle', 'btlv', 'waza', 'sequence', 'ew%03d' % number).replace(os.sep, '/')
