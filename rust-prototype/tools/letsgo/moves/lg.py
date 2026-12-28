"""Let's Go's move timeline (bin/battle/waza/sequence/ew<number>.bseq) read into the move form (FORM.md). The records' names are not
in the file: form.KINDS holds those worked out from Brilliant Diamond's twins. A record of an opcode without one is counted, never
guessed."""
import struct

import lg_timeline as timeline

from . import form

TEXT = {0x36: 256, 0x4d: 256, 0x67: 256}
STATE = 0x6a            # the name of the animation a model is in: its own where it has one


def _int(w):
    return w - 0x100000000 if w >= 0x80000000 else w


def _num(w):
    return round(struct.unpack('<f', struct.pack('<I', w))[0], 4)


def _values(kind, words):
    out = {}
    for name, sort, at, _ in kind.fields:
        if at is None or at + (3 if sort == '3' else 1) > len(words):
            continue
        if name == 'by_size' and words[at] != 1:        # (absent: the file's own lengths)
            continue
        if name == 'axes':                                 # three switches, and nothing is said where all are on
            if list(words[at:at + 3]) != [1, 1, 1]:
                out[name] = list(words[at:at + 3])
            continue
        out[name] = _int(words[at]) if sort == 'i' else _num(words[at]) if sort == 'f' else [_num(w) for w in words[at:at + 3]]
    return out


def _name(record, size=256):
    text = timeline.text_at(record.params, size=size)
    return text.rsplit('/', 1)[-1] if text else None


# Readings from the files alone, each OFF: what a record's words would mean, not seen in the game. A look that confirms one
# turns it on by adding its number to CONFIRMED, and nothing else.
#   0x69, words (a number 0 to 2, 0), on a model's track beside its size: how fast the model's own motion plays.
#   0x1b, one word, 0 early in a move and 1 at its end: the others shown again.
#   'side', the numbers 20 and 21 on the tracks: what stands at one frame with both is mirrored in the second (angles and places
#     with their signs turned, a particle file named _Reverse), and stands beside the numbers 110 to 113, so it is a thing of its
#     own: by the user's side. That 20 is the player's and 21 the foe's is the reading.
READINGS = {
    0x69: lambda words, handle: dict(do='model_speed', handle=handle, speed=_num(words[0])),
    0x1b: lambda words, handle: dict(do='visible_others', visible=words[0]),
}
# 0x69 is read (the owner's reel wants IRON TAIL from Let's Go's files; the game plays `model_speed`).
CONFIRMED = (0x69, 0x1b)


HEARD = 0x78


def step(record):
    """The step of one record, or None when it has no name."""
    base = {'at': record.start, 'to': record.end}
    if record.op == timeline.SOUND:
        cue = _name(record, 64)
        return dict(base, do='sound', cue=cue) if cue else None
    camera = timeline.text_at(record.params)
    if camera and camera.startswith(timeline.CAMERA_DIR):
        return dict(base, do='camera_file', file=camera[len(timeline.CAMERA_DIR):])
    if record.op in CONFIRMED:
        return dict(base, likely=True, **READINGS[record.op](timeline.words(record.params), record.track & 0xFFFF))
    # A command nothing names (0x3b): where its first word is 1 and it points straight up, the set's particles drift that far up
    # over its frames (STEALTH ROCK's rocks, seen in frames to rise, slowly and all at once; a reading). Its other forms are not read.
    if record.op == 0x3b:
        words = timeline.words(record.params)
        if len(words) < 4 or words[0] != 1 or _num(words[1]) or _num(words[3]):
            return None
        return dict(base, do='particle_drift', handle=record.track & 0xFFFF, rise=_num(words[2]))
    kind = form.BY_OP.get(record.op)
    if kind is None:
        return None
    if form.handle_of(kind.do):
        base.update(do=kind.do, handle=record.track & 0xFFFF)
    else:
        base.update(do=kind.do)
    if record.op == STATE:
        name = _name(record, 64)
        if name:
            base['state'] = name
    elif record.op in TEXT:
        name = _name(record)
        if name is None:
            return None
        base['file'] = name
        # A particle's record holds five words after its path; the fifth is the frames the file has already run (a reading).
        words = timeline.words(record.params)
        if record.op == 0x36 and len(words) > 66 and words[66]:        # the third: how it is drawn (0, the world's, is not said)
            base['draw_type'] = _int(words[66])
        if record.op == 0x36 and len(words) > 68 and words[68]:
            base['ahead'] = _int(words[68])
    else:
        base.update(_values(kind, timeline.words(record.params)))
        if base.get('turn') == [0.0] * 3:       # a follower's own turn (words 15 to 17): none is not said
            del base['turn']
    if kind.do == 'particle_follow_model' and base.get('model', -1) >= 0:     # words 1 to 8: the point of the model, by name
        point = b''.join(struct.pack('<I', w) for w in timeline.words(record.params)[1:9]).split(b'\0')[0].decode('latin1')
        if point:
            base['point_of'] = point
    if record.op == 0x3d:                                                     # words 1 to 11: the trainer's joint, by name
        base['joint'] = b''.join(struct.pack('<I', w) for w in timeline.words(record.params)[1:12]).split(b'\0')[0].decode('latin1')
    if record.op == 0xa6 and base.get('trainer') not in (0, 1, 2, 3):          # (4 is not read)
        return None
    if record.track >> 16:                              # two records of one frame for two settings: which is which is not known
        base['variant'] = record.track >> 16
    if kind.likely:
        base['likely'] = True
    return base


CHAIN = 0xbc


def by_side(steps):
    """Marks each pair of steps numbered 20 and 21 with the side of the user it plays for; a step with no partner plays for both."""
    for second in [s for s in steps if s.get('variant') == 21 and s.get('do') != 'model_light']:      # (the player takes the light's 21)
        first = next((s for s in steps if s.get('variant') == 20
                      and all(s.get(k) == second.get(k) for k in ('do', 'at', 'handle'))), None)
        if first:
            for user, one in enumerate((first, second)):
                del one['variant']
                one['user'] = user


def read(data, number):
    """The move of a timeline's bytes. lg_timeline.TimelineError when the file does not read."""
    _, last, records = timeline.parse(data)
    steps, unread, hits = [], [], []
    # 0x78 beside a sound's cue, on its frame and track: its second word is whom the sound is heard from (`heard`: 0 the user,
    # 1 the target; a reading: the side of the particle placed at that frame in 143 of 144 cases).
    heard = {}
    for record in records:
        if record.op == HEARD:
            words = timeline.words(record.params)
            if len(words) > 1 and words[1] in (0, 1):
                heard[record.start, record.track] = words[1]
    for record in records:
        if record.op in (timeline.LABEL, 0x00):
            continue
        if record.op == CHAIN:
            # Six (first frame, last frame) pairs, one a hit; an end of 0 is no hit. A reading: Brilliant Diamond's same moves
            # have SpecialChainAttakDefine there, with such pairs.
            words = timeline.words(record.params)
            hits = [[words[i], words[i + 1]] for i in range(0, len(words) - 1, 2) if words[i + 1] > 0]
            continue
        made = step(record)
        if made and made['do'] == 'sound' and (record.start, record.track) in heard:
            made['heard'] = heard[record.start, record.track]
        if made is None:
            unread.append(('0x%02x' % record.op, record.start))
        else:
            steps.append(made)
    if 'side' in CONFIRMED:
        by_side(steps)
    move = form.move(number, 'letsgo', last, steps, unread)
    if hits:
        move['hits'] = hits
    return move
