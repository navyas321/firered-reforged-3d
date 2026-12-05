"""Let's Go move timelines (bin/battle/waza/sequence/*.bseq, magic 'SESD', version 3): the reader for the importer of
Let's Go's move effects (design 0.11.0 "a look for every move", ML-11).

A file is 'SESD', u32 version (3), u32 first frame, u32 last frame, then records, then u32 0xFFFFFFFF.
A record is u32 start frame, u32 end frame, u32 track, u16 0, u16 opcode, then the opcode's parameters, a number of 4-byte
words that is fixed per opcode. The file does not write that number: OP_SIZES holds ONE length per opcode, proved by the
derivation described there, and a file is read only when exactly one walk of its records reaches the end marker; otherwise it is
not read and the importer lists it with the reason. No length is ever picked among several. ee610 and ee620 (no move timelines)
are simply not opened.

ONLY the records proved by their own text are read; every other record is counted by opcode and skipped, never guessed:
  0x36  a particle file starts      parameters: a 256-byte zero-padded path ('data:/bin/battle/waza/particle/ew052/ew052_hit.ptcl'),
                                    then numbers. Proved: the path is text.
  0x4d  an effect model             a 256-byte path to a .gfbmdl, then numbers. Proved by the text.
  0x67  its animation               a 256-byte path to a .gfbanmcfg (the animation config, beside the .gfbanm of the same name).
  0x70  a sound cue                 a 64-byte name ('Play_SE_w0098'), then a number. Kept only as a timing mark: Let's Go's
                                    sounds are Wwise and are not used (design ML-4).
  0x73  a label                     a 64-byte name ('Waza_ew0052').
  0x3a  the place record, LIKELY (not proved: the numbers are not text): word 0 the side (0 the attacker, 1 the target), word 1
        the attach number. Its other words are not read.
  a camera (O4, MO-37): ANY other record whose first 256 bytes are the text of a path under 'data:/bin/battle/waza/camera/' names a camera
        file at its start frame. Proved by the text alone; the camera file's own curves are not read (its format is not proved), the game cuts
        to a shot of its own at that frame.
The track (the record's third word) is the handle an effect keeps: a place or an animation record belongs to the particle file or
model that has the same track and is running at its frame.
"""
import re
import struct
import sys

END = 0xFFFFFFFF
PARTICLE, MODEL, MODEL_ANIM, SOUND, LABEL, PLACE = 0x36, 0x4d, 0x67, 0x70, 0x73, 0x3a
READ_OPS = (PARTICLE, MODEL, MODEL_ANIM, SOUND, LABEL, PLACE)
PARTICLE_DIR = 'data:/bin/battle/waza/particle/'
MODEL_DIR = 'data:/bin/battle/waza/model/'
CAMERA_DIR = 'data:/bin/battle/waza/camera/'

# opcode -> its length in 4-byte words. The file does not write the length; it is PROVED per opcode like this (derive_sizes, run
# over all 353 timelines; the tests re-run it when the files are present): start from OP_CANDIDATES (the gaps seen between record
# heads: far too loose to read a file with, 310 of the 353 files can then be walked to the end marker in more than one way);
# a timeline is "unique" when exactly one walk of its records reaches the end marker; the lengths such a timeline uses are
# proved; with the lengths proved so far the other timelines are tried again, and so on until nothing is added. Result: 350 of
# 353 timelines are unique, 114 opcodes are proved, and EVERY proved opcode has exactly one length (no unique walk ever used a
# second length for an opcode). Under these lengths ee301, ee610 and ee620 have no walk (an opcode whose length is not proved, or a
# damaged file) and are not read; the importer does not even open them (no move timelines). All 253 move timelines are read.
OP_SIZES = {
    0x00: 0, 0x02: 11, 0x03: 15, 0x04: 16, 0x05: 2, 0x06: 1, 0x07: 6, 0x08: 7,
    0x09: 5, 0x0a: 9, 0x0b: 3, 0x0c: 2, 0x0d: 1, 0x0e: 1, 0x0f: 2, 0x10: 2,
    0x11: 18, 0x12: 18, 0x14: 2, 0x15: 2, 0x18: 9, 0x1b: 1, 0x1c: 7, 0x1e: 3,
    0x20: 5, 0x23: 15, 0x24: 21, 0x25: 11, 0x26: 1, 0x29: 2, 0x2a: 6, 0x2b: 5,
    0x2c: 137, 0x2e: 146, 0x31: 1, 0x32: 1, 0x33: 3, 0x34: 1, 0x36: 69, 0x37: 0,
    0x38: 0, 0x39: 8, 0x3a: 15, 0x3b: 7, 0x3c: 10, 0x3e: 5, 0x3f: 5, 0x40: 5,
    0x42: 5, 0x44: 18, 0x45: 8, 0x47: 1, 0x48: 4, 0x4b: 5, 0x4d: 68, 0x4e: 4,
    0x4f: 0, 0x50: 8, 0x51: 15, 0x54: 5, 0x55: 5, 0x56: 5, 0x58: 5, 0x5a: 1,
    0x5c: 8, 0x5e: 11, 0x60: 4, 0x62: 6, 0x67: 64, 0x69: 2, 0x6a: 16, 0x6e: 5,
    0x70: 17, 0x71: 33, 0x73: 16, 0x74: 3, 0x77: 6, 0x78: 6, 0x79: 5, 0x7c: 3,
    0x7d: 1, 0x7e: 1, 0x7f: 1, 0x80: 2, 0x82: 5, 0x83: 4, 0x84: 2, 0x85: 1,
    0x86: 6, 0x88: 6, 0x8b: 5, 0x8c: 4, 0xa1: 6, 0xa2: 16, 0xa3: 2, 0xa4: 1,
    0xa6: 2, 0xa7: 1, 0xaa: 17, 0xb1: 0, 0xb2: 4, 0xb4: 0, 0xb5: 1, 0xb8: 2,
    0xb9: 2, 0xba: 2, 0xbc: 12, 0xbd: 1, 0xc6: 2, 0xc7: 2, 0xc8: 2, 0xcb: 7,
    0xcc: 2, 0xd0: 7,
}

# The candidates the derivation starts from (sizes seen in the gaps between record heads). Never used to read a file.
OP_CANDIDATES = {
    0x00: [0], 0x02: [11, 15, 19, 10], 0x03: [15, 14, 19], 0x04: [15, 16],
    0x05: [2, 1], 0x06: [1, 0], 0x07: [6, 10, 5, 14], 0x08: [7, 6],
    0x09: [5, 4, 9, 37], 0x0a: [9], 0x0b: [3], 0x0c: [2, 6, 1, 10],
    0x0d: [1, 0, 5], 0x0e: [1, 5], 0x0f: [2], 0x10: [2, 6, 1],
    0x11: [18, 17, 22], 0x12: [18], 0x14: [2, 1, 10], 0x15: [2],
    0x18: [9, 8, 13], 0x1b: [1, 0, 9], 0x1c: [7, 11], 0x1e: [3, 2, 7],
    0x20: [5], 0x23: [15, 14], 0x24: [21, 20, 25, 24, 61], 0x25: [11, 10, 15],
    0x26: [1, 0, 5], 0x29: [2, 0], 0x2a: [6, 5, 10], 0x2b: [5, 4],
    0x2c: [137, 136], 0x2e: [145, 146], 0x31: [0, 1, 5], 0x32: [1, 4],
    0x33: [3], 0x34: [1, 0], 0x36: [69, 68], 0x37: [0, 4],
    0x38: [0, 4], 0x39: [8, 12, 7], 0x3a: [15, 14, 19], 0x3b: [7],
    0x3c: [10, 9], 0x3d: [14, 15], 0x3e: [5, 13, 4, 9, 12], 0x3f: [5, 4, 9],
    0x40: [5, 4], 0x42: [5], 0x43: [6], 0x44: [18, 17],
    0x45: [8], 0x47: [1, 5], 0x48: [4], 0x4b: [5],
    0x4d: [68, 67], 0x4e: [4, 8], 0x4f: [0], 0x50: [12, 8, 11, 7],
    0x51: [15, 19, 14, 18], 0x54: [5, 4, 13], 0x55: [5, 4], 0x56: [5],
    0x58: [5], 0x5a: [1], 0x5c: [8, 7], 0x5e: [11],
    0x60: [4], 0x62: [6, 5], 0x64: [], 0x65: [],
    0x67: [64, 63], 0x69: [2, 1], 0x6a: [16, 15, 20], 0x6e: [5, 0, 4, 1],
    0x6f: [1, 0], 0x70: [17, 16, 21, 0, 49, 25], 0x71: [33, 1, 32], 0x72: [1, 0],
    0x73: [16, 20, 0, 15, 48, 40, 60, 52, 24], 0x74: [3, 2, 1, 7], 0x75: [0], 0x77: [6],
    0x78: [6, 0, 5, 10, 30, 14], 0x79: [5, 0, 1, 13], 0x7a: [0], 0x7b: [1, 0],
    0x7c: [3, 7, 2], 0x7d: [1, 5, 0, 9], 0x7e: [1, 0, 5], 0x7f: [1, 5],
    0x80: [2, 1], 0x82: [5, 4], 0x83: [4, 8], 0x84: [2, 1, 6],
    0x85: [1, 5], 0x86: [6], 0x88: [6, 5], 0x8b: [5],
    0x8c: [4, 3], 0xa1: [5, 6], 0xa2: [16, 19], 0xa3: [2],
    0xa4: [1, 0, 5], 0xa6: [2, 10, 6, 1], 0xa7: [1, 0, 9], 0xaa: [17, 16, 21],
    0xb1: [0], 0xb2: [4, 3], 0xb4: [0, 3, 4], 0xb5: [1],
    0xb8: [2, 6], 0xb9: [2, 1], 0xba: [2, 1], 0xbc: [16, 12, 20, 52],
    0xbd: [1], 0xc6: [2, 1], 0xc7: [2], 0xc8: [2, 1],
    0xca: [2, 6], 0xcb: [7], 0xcc: [2, 1], 0xd0: [7],
}


class TimelineError(ValueError):
    pass


class AmbiguousTimeline(TimelineError):
    """More than one walk of the records reaches the end marker: the file is not read (a guess would be needed)."""


class Record:
    __slots__ = ('offset', 'start', 'end', 'track', 'op', 'params')

    def __init__(self, offset, start, end, track, op, params):
        self.offset, self.start, self.end, self.track, self.op, self.params = offset, start, end, track, op, params

    def __repr__(self):
        return f'Record(op=0x{self.op:02x}, frames {self.start}-{self.end}, track {self.track})'


def _u32(d, o):
    return struct.unpack_from('<I', d, o)[0]


def head_at(d, o):
    """A record head at o: (start, end, track, opcode), or None if the four words cannot be one."""
    if o + 16 > len(d):
        return None
    s, e, t, w = struct.unpack_from('<IIII', d, o)
    if w & 0xFFFF or (w >> 16) > 0x1FF or s > e or e > 0xFFFF or t > 0xFFFFFF:
        return None
    return s, e, t, w >> 16


def walks(d, sizes):
    """(number of walks of the records that reach the end marker exactly, capped at 2; one of them as [(offset, head, words)]).
    `sizes`: opcode -> the lengths to try (a list). A record whose opcode is not in `sizes` ends the walk."""
    memo = {}
    sys.setrecursionlimit(max(sys.getrecursionlimit(), 20000))

    def go(o):
        if o in memo:
            return memo[o]
        memo[o] = (0, None)
        if o + 4 == len(d) and _u32(d, o) == END:
            memo[o] = (1, [])
            return memo[o]
        h = head_at(d, o)
        if h is None or h[3] not in sizes:
            return memo[o]
        count, best = 0, None
        for n in sizes[h[3]]:
            nxt = o + 16 + 4 * n
            if nxt + 4 > len(d):
                continue
            k, rest = go(nxt)
            if k:
                count += k
                if best is None:
                    best = [(o, h, n)] + rest
                if count >= 2:
                    break
        memo[o] = (min(count, 2), best)
        return memo[o]

    return go(16)


def parse(d, sizes=None):
    """(first, last, [Record]) of a timeline. TimelineError when the records cannot be walked to the end marker (or hold an
    opcode whose length is not proved), AmbiguousTimeline when more than one walk reaches it."""
    if d[:4] != b'SESD' or len(d) < 20:
        raise TimelineError('not a timeline (SESD)')
    if _u32(d, 4) != 3:
        raise TimelineError(f'timeline version {_u32(d, 4)}, not 3')
    table = {op: [n] for op, n in OP_SIZES.items()} if sizes is None else sizes
    table = {op: (n if isinstance(n, list) else [n]) for op, n in table.items()}
    count, walk = walks(d, table)
    if count == 0:
        raise TimelineError('no walk of the records reaches the end marker (an opcode whose length is not proved, or a damaged file)')
    if count > 1:
        raise AmbiguousTimeline('more than one walk of the records reaches the end marker')
    records = [Record(o, s, e, t, op, d[o + 16:o + 16 + 4 * n]) for o, (s, e, t, op), n in walk]
    return _u32(d, 8), _u32(d, 12), records


def derive_sizes(files):
    """The proof of OP_SIZES (see above): {opcode: sorted lengths} from the timelines' bytes (a list), by the fixpoint."""
    proved = {}
    while True:
        allowed = {op: (sorted(proved[op]) if op in proved else list(c)) for op, c in OP_CANDIDATES.items()}
        changed = False
        for d in files:
            count, walk = walks(d, allowed)
            if count == 1:
                for _o, h, n in walk:
                    if n not in proved.setdefault(h[3], set()):
                        proved[h[3]].add(n)
                        changed = True
        if not changed:
            return {op: sorted(v) for op, v in sorted(proved.items())}


def text_at(params, offset=0, size=256):
    """The zero-terminated ASCII text of a fixed field of the parameters, or None when it is not printable text."""
    raw = params[offset:offset + size]
    end = raw.find(b'\0')
    raw = raw[:end] if end >= 0 else raw
    if not raw or not re.fullmatch(rb'[\x20-\x7e]+', raw):
        return None
    return raw.decode('ascii')


def words(params):
    return struct.unpack_from('<%dI' % (len(params) // 4), params)


def stem(path):
    return path.rsplit('/', 1)[-1].rsplit('.', 1)[0]


def is_hit_name(name):
    """A part whose name holds `hit` as a word: ew052_hit, ew055_df_hit, ew003_hit01 (not 'white' or 'hitch')."""
    return any(re.fullmatch(r'hits?\d*', t) for t in re.split(r'[_\-]', stem(name).lower()))


def summarize(d):
    """What the proved records of one timeline say (the keys are the manifest's):
    first, last; labels; sounds (timing marks); particles: file, start, end, handle, places [{frame, side, attach}]
    (side and attach are LIKELY); models: file, start, end, handle, animation (path of the .gfbanmcfg or None);
    hit: the earliest particle or model whose name holds `hit` ({frame, file}) or None;
    skipped: record count per opcode for every record not read."""
    first, last, records = parse(d)
    out = dict(first=first, last=last, labels=[], sounds=[], particles=[], models=[], cameras=[], hit=None, skipped={})
    places, anims = [], []
    for r in records:
        if r.op not in READ_OPS:
            p = text_at(r.params)
            if p and p.startswith(CAMERA_DIR):
                out['cameras'].append(dict(frame=r.start, file=p[len(CAMERA_DIR):]))
                continue
        if r.op == PARTICLE:
            p = text_at(r.params)
            if p and p.startswith(PARTICLE_DIR):
                out['particles'].append(dict(file=p[len(PARTICLE_DIR):], start=r.start, end=r.end, handle=r.track, places=[]))
                continue
        elif r.op == MODEL:
            p = text_at(r.params)
            if p and p.startswith(MODEL_DIR):
                out['models'].append(dict(file=p[len(MODEL_DIR):], start=r.start, end=r.end, handle=r.track, animation=None,
                                          animation_start=None))
                continue
        elif r.op == MODEL_ANIM:
            p = text_at(r.params)
            if p and p.startswith(MODEL_DIR):
                anims.append((r, p[len(MODEL_DIR):]))
                continue
        elif r.op == SOUND:
            p = text_at(r.params, size=64)
            if p:
                out['sounds'].append(dict(frame=r.start, cue=p))
                continue
        elif r.op == LABEL:
            p = text_at(r.params, size=64)
            if p:
                out['labels'].append(dict(frame=r.start, text=p))
                continue
        elif r.op == PLACE and len(r.params) >= 8:
            w = words(r.params)
            places.append((r, w[0], w[1]))
            continue
        key = f'0x{r.op:02x}'
        out['skipped'][key] = out['skipped'].get(key, 0) + 1
    # A place record belongs to the particle file with its track that is running at the record's frame (the latest start
    # wins when two run); an animation record to the model with its track that has started by then.
    for r, side, attach in places:
        owners = [p for p in out['particles'] if p['handle'] == r.track and p['start'] <= r.start <= p['end']]
        if owners:
            max(owners, key=lambda p: p['start'])['places'].append(dict(frame=r.start, side=side, attach=attach))
        else:
            out['skipped']['0x3a'] = out['skipped'].get('0x3a', 0) + 1
    for r, path in anims:
        owners = [m for m in out['models'] if m['handle'] == r.track and m['start'] <= r.start]
        if owners:
            m = max(owners, key=lambda m: m['start'])
            m['animation'], m['animation_start'] = path, r.start
        else:
            out['skipped']['0x67'] = out['skipped'].get('0x67', 0) + 1
    named = [dict(frame=p['start'], file=p['file']) for p in out['particles'] if is_hit_name(p['file'])]
    named += [dict(frame=m['start'], file=m['file']) for m in out['models'] if is_hit_name(m['file'])]
    out['hit'] = min(named, key=lambda h: h['frame']) if named else None
    out['skipped'] = dict(sorted(out['skipped'].items()))
    return out


MOVE_FILE = re.compile(r'^ew(\d{3,4})(?:_([a-z0-9]+))?$')


def move_of(file_stem):
    """(the game's move number, the part suffix or None) of a timeline's file name, or None for a timeline that is no move's.
    The rule for the 25 files with a suffix: `ewNNN` is move NNN's own timeline; `ewNNN_attack`, `_turn`, `_back`, `_bomb`,
    `_barrierbreak`, `_1`, `_2`, `_3` are further parts of the same move (the second turn, the return, the stages),
    kept under that move by their suffix."""
    m = MOVE_FILE.match(file_stem)
    return (int(m.group(1)), m.group(2)) if m else None
