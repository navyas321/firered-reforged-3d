"""The ball's light made as moves are: the send-outs (ee410, ee420, ee630), the recall (ee610) and the faint (ee620). The battle
keeps its own trainer, balls, sounds and cries, and the Pokemon stands in its wait clip: those parts are taken out of the file
here, and what the battle times itself by is written beside the steps (`marks`), read from the file and never typed."""
import os

import battle_views
import lg_timeline

# The number each file calls the Pokemon it is about (ee410 is the player's own: 4).
SUBJECT = {'ee410': 4, 'ee420': 0, 'ee630': 0, 'ee610': 0, 'ee620': 0}
EVENTS = tuple(SUBJECT)
RETURNS = ('ee610', 'ee620')        # these bring their camera; the two starts' clips are the battle's views
FALL = 17                           # the motion of a Pokemon that faints
BALL_MODEL, LANDED_BALL = 0x4e, 2   # "a model the battle owns is taken", its kind word 2: the ball lying on the floor
# Records the battle plays itself (the throw, the balls, the camera clip with a number before its path), and those with no name,
# which show nothing in the kept frames that a named step does not make.
BATTLES = frozenset(('0x2e', '0x4e', '0x4f', '0x5e', '0xaa'))
UNNAMED = frozenset(('0x31', '0x32', '0x33', '0x34', '0x38', '0x7f', '0x88', '0xb1', '0xb2', '0xa3', '0xa6'))
# `open`: an emitter whose picture is solid to its edge is drawn as nothing (ee600_center's smoke_impact).
STAND_INS = {'ee610': ('open',), 'ee620': ('open',)}


def _marks(stem, steps, data):
    """The frames the battle times itself by, told from the steps of the lower of each pair."""
    low = battle_views.lowest(steps)

    def first(do, pick=lambda s: True):
        return next((s for s in low if s['do'] == do and pick(s)), None)

    out = {}
    cry = first('cry')
    if stem in RETURNS:
        if first('motion', lambda s: s.get('motion') == FALL):
            out['fall'] = first('motion', lambda s: s.get('motion') == FALL)['at']
        if cry:
            out['cry'] = cry['at']
        out['unseen'] = first('visible', lambda s: not s['visible'] and s['at'])['at']
        return out
    shown = first('visible', lambda s: s['visible'])['at']
    ball = next(r for r in lg_timeline.parse(data)[2] if r.op == BALL_MODEL and lg_timeline.words(r.params)[2] == LANDED_BALL)
    out.update(land=first('sound', lambda s: s['cue'].endswith('_ball_drop'))['at'], appear=first('particle')['at'], shown=shown,
               grown=first('scale', lambda s: s['at'] == shown and s['to'] > shown)['to'], ball_gone=ball.end)
    if cry:
        out['cry'] = cry['at']
    return out


def shape(stem, move, data):
    """(the move as the battle plays it, its marks) of event `stem`'s read `move` and its file's bytes."""
    subject = SUBJECT[stem]
    marks = _marks(stem, move['steps'], data)
    place = next((s['pos'] for s in battle_views.lowest(move['steps']) if s['do'] == 'trainer_place'), None)
    particles = {s['handle'] for s in move['steps'] if s['do'] == 'particle'}
    steps = []
    for step in move['steps']:
        do = step['do']
        if do in ('sound', 'cry', 'motion', 'camera_file', 'away', 'trainer_place', 'trainer_seen', 'particle_follow_model') or do.startswith('model'):
            continue
        # The camera of a return is its baked view; a start's is the battle's view too.
        if do.startswith('camera') and stem != 'ee630' or do.startswith('particle') and step.get('handle') not in particles:
            continue
        if 'who' in step:
            if step['who'] not in (0, subject):
                continue
            step = dict(step, who=0)
        if do == 'particle_to_joint':
            kept = {k: v for k, v in step.items() if k not in ('trainer', 'joint')}
            step = dict(kept, do='particle_to_point', point=place, waist=1)
        steps.append(step)
    unread = [u for u in move['unread'] if u['code'] not in BATTLES | UNNAMED]
    return dict(move, steps=steps, unread=unread), marks


def view(stem, data, waza, camera):
    """A file's own camera (a return's, or a move's that names a camera file): its clip from the frame the file takes the camera to
    where it gives it back, baked as the battle's views are. `camera(folder, leaf)` reads a clip."""
    named = None
    for r in lg_timeline.parse(data)[2]:
        at = r.params.find(lg_timeline.CAMERA_DIR.encode())
        if at >= 0:
            named = r.params[at + len(lg_timeline.CAMERA_DIR):].split(b'\0')[0].decode('latin-1').rsplit('.', 1)[0]
            break
    if not named:
        raise ValueError(stem + ' names no camera clip')
    from moves import lg
    steps = lg.read(data, int(stem[2:]))['steps']
    start = min((s['at'] for s in steps if s['do'] == 'camera_file'), default=0)
    # (a reset at the file's own frame clears what stood before it, TELEPORT and SELF-DESTRUCT: the next one gives the camera back)
    end = min(s['at'] for s in steps if s['do'] == 'camera_reset' and s['at'] > start)
    folder, _, leaf = named.rpartition('/')
    track = battle_views.bake(camera(os.path.join(waza, 'camera', folder), leaf), start, [], end)
    return dict(track, name=stem, avoid=[], anchor=battle_views.FEET, throw=0, appear=0)
