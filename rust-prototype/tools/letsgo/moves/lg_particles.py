"""A Let's Go particle file's emitters read into the move form's emitter record (FORM.md, "Particle files").

An emitter's block has no field names. The offsets below were set against Brilliant Diamond's named particle systems of the same
files and names (2,894 twin pairs); what did not follow its twin there is not read."""
import struct

import lg_particle

BLOCK = 0xac0
# (count word, table): keys of four floats, the last the time within a life (0 to 1)
COLOUR, ALPHA, COLOUR_2, ALPHA_2, GROW = (0x60, 0x3c0), (0x64, 0x440), (0x68, 0x4c0), (0x6c, 0x540), (0x70, 0x600)


def _f(b, at):
    return round(struct.unpack_from('<f', b, at)[0], 4)


def _i(b, at):
    return struct.unpack_from('<i', b, at)[0]


def _three(b, at):
    return [_f(b, at + 4 * i) for i in range(3)]


def _keys(b, where, wide):
    """[[time, value x wide]] of a table, as many keys as its count word says."""
    count, table = where
    n = _i(b, count)
    if not 0 < n <= 8:
        return []
    return [[_f(b, table + 16 * k + 12)] + [_f(b, table + 16 * k + 4 * i) for i in range(wide)] for k in range(n)]


# how the picture is laid on what is behind it
BLENDS = ('over', 'add', 'subtract', 'screen', 'multiply')
# the volume particles are born in, by its number (circle: the edge; disc: all of it; ball: a filled sphere; drum: a filled cylinder)
SHAPES = ('point', 'circle', 'circle', 'disc', 'sphere', 'sphere', 'sphere', 'ball', 'cylinder', 'drum', 'box', 'block', 'line', 'line',
          'rectangle', 'mesh')


def _motion(block):
    """Falling, drag, turning, laying on and the shape of birth: what an emitter says only where it is not the usual."""
    e = {}
    fall = [round(_f(block, 0xbc) * _f(block, 0xb0 + 4 * i), 4) + 0.0 for i in range(3)]
    if any(fall):
        e['fall'] = fall
    if 0 < _f(block, 0xc0) < 1:
        e['drag'] = _f(block, 0xc0)
    spin, more = _f(block, 0x728), _f(block, 0x738)
    if spin or more:
        e['spin'], e['spin_random'] = spin, more
        if 0 < _f(block, 0x72c) < 1:
            e['spin_drag'] = _f(block, 0x72c)
    e['blend'] = BLENDS[block[0x89e]] if block[0x89e] < len(BLENDS) else 'over'
    if _f(block, 0x3b0) not in (0.0, 1.0):
        e['bright'] = _f(block, 0x3b0)
    e['shape'] = SHAPES[block[0x838]] if block[0x838] < len(SHAPES) else 'point'
    if 0 < _f(block, 0x840) < 6.28:
        e['arc'] = _f(block, 0x840)
    return e


def emitter(name, block):
    e = {'name': name, 'delay': _i(block, 0x7f4), 'duration': _i(block, 0x7fc), 'count': _f(block, 0x800), 'every': _i(block, 0x808) + 1,
         'life': _i(block, 0x8b8), 'life_random': round(_i(block, 0x8bc) / 100, 4),
         'size': _three(block, 0x9c0), 'size_random': [round(v / 100, 4) for v in _three(block, 0x9cc)],
         'speed': _f(block, 0x964), 'push': _f(block, 0x968), 'direction': _three(block, 0x96c),
         'radius': _three(block, 0x85c), 'position_random': _f(block, 0x810), 'follows': block[0x753] != 1}
    e.update(_motion(block))
    if _f(block, 0x718):                                # a random turn at birth; the turn all start with is not read
        e['turn_random'] = abs(_f(block, 0x718))
    if block[0x7f2]:                                    # it fires by the distance it goes, not by the clock
        e['travels'] = True
        unit = _f(block, 0x824)                         # one particle each this far (read by its place after gravity: a reading)
        if unit > 0:
            e['per_unit'] = round(1 / unit, 6)
            del e['count'], e['every']
    for key, where, wide in (('colour', COLOUR, 3), ('alpha', ALPHA, 1), ('colour_2', COLOUR_2, 3), ('alpha_2', ALPHA_2, 1), ('grow', GROW, 3)):
        keys = _keys(block, where, wide)
        if keys:
            e[key] = keys
    # without keys a colour (and an alpha) is one for the whole life, written beside them
    e.setdefault('colour', [[0.0] + _three(block, 0x9a0)])
    e.setdefault('alpha', [[0.0, _f(block, 0x9ac)]])
    second = _three(block, 0x9b0)                       # white is the usual, black what an unset block holds
    if second not in ([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]):
        e.setdefault('colour_2', [[0.0] + second])
    return e


def path_of(held):
    """[[frame, x, y, z]] of an emitter's own movement (its `EAET` part: three words, the second the number of keys, then a
    position and its frame each, the frames from the emitter's start); empty where the bytes are not that."""
    if len(held) < 12:
        return []
    n = struct.unpack_from('<I', held, 4)[0]
    if len(held) != 12 + 16 * n:
        return []
    keys = [struct.unpack_from('<4f', held, 12 + 16 * k) for k in range(n)]
    return [[round(t, 4), round(x, 4) + 0.0, round(y, 4) + 0.0, round(z, 4) + 0.0] for x, y, z, t in keys]


def read(data):
    """The emitters of a particle file's bytes, in the file's order, each with its set's name."""
    if data[:4] != b'VFXB':
        raise lg_particle.ParticleError('not VFXB')
    flat = lg_particle.flatten(lg_particle.walk(data, 0x40))
    out = []
    for es in (s for s in flat if s['tag'] == 'ESET'):
        for e in (k for k in flat if k['tag'] == 'EMTR' and es['at'] < k['at'] < es['at'] + es['size']):
            cuts = [k['at'] for k in e['attrs'] + e['kids'] if e['data'] < k['at'] < e['at'] + e['size']]
            block = data[e['data']:min(cuts + [e['at'] + e['size']])]
            if len(block) != BLOCK:
                raise lg_particle.ParticleError('an emitter block of %d bytes, not %d' % (len(block), BLOCK))
            made = emitter(lg_particle.cstr(data, e['data'] + 0x10), block)
            for part in e['attrs']:
                path = path_of(data[part['data']:part['at'] + part['size']]) if part['tag'] == 'EAET' else []
                if path:
                    made['path'] = path
            out.append(made)
    return out
