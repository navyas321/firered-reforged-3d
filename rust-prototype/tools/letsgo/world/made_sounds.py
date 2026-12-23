"""Let's Go's sound points (placement list 21: the fountains of Cerulean, Celadon and Silph Co's lobby, and a box in the Vermilion gym), as a zone file writes them (`sounds`), and their
waves and how far they carry as world/sounds.json and world/sounds/<wave>.wav.

A point names the event that starts it and the one that stops it (System_Common.bnk). The sound is heard at the point, or anywhere in its
box, and fades with the distance from it by the curve its bank holds (volume against units of Let's Go's; a reading: a value v of the curve
is heard at 1 + v)."""
import json
import os
import struct

from .zones import CELL

LIST = 21
BANK = 'bin/sound/NX64/wwise/bank/System_Common.bnk'
ATTENUATION = 14
VOLUME = 0                  # the id of a sound's own volume among its values, in dB
# Events no file says what they are: left silent until one does (the box in the Vermilion gym). The fountains' stand at the fountains.
NOT_PLAYED = frozenset((0x6c281bff,))


def placed(rows, origin):
    """The `sounds` of a zone from the rows of its list 21 (source.rows)."""
    out = []
    for row in rows:
        if not row or 'sound' not in row or row['sound']['event'] in NOT_PLAYED:
            continue
        x, y, z = row['at']
        said = {'event': '%08x' % row['sound']['event'], 'at': [round(x / CELL - origin[0], 3), round(y / CELL, 3), round(z / CELL - origin[1], 3)]}
        if row['sound']['half']:
            said['half'] = [round(v / CELL, 3) for v in row['sound']['half']]
        out.append(said)
    return out


def heard(world):
    """Every event a zone of the made world places, as its number."""
    top, out = os.path.join(world, 'zones'), set()
    for name in sorted(os.listdir(top)):
        if name.endswith('.json'):
            with open(os.path.join(top, name), encoding='utf-8') as f:
                out.update(int(s['event'], 16) for s in json.load(f).get('sounds', []))
    return sorted(out)


def carry(body):
    """The first volume curve of an attenuation's bytes, as [[cells, gain]]; None where none reads."""
    for at in range(len(body) - 2):
        scaling, n = body[at], struct.unpack_from('<H', body, at + 1)[0]
        if scaling != 2 or not 2 <= n <= 16 or at + 3 + 12 * n > len(body):
            continue
        points = [struct.unpack_from('<ffI', body, at + 3 + 12 * i) for i in range(n)]
        if (points[0][0] == 0 and all(a[0] < b[0] for a, b in zip(points, points[1:]))
                and all(-1 <= p[1] <= 0 and p[2] <= 9 for p in points)):
            return [[round(d / CELL, 3), round(1 + v, 4)] for d, v, _ in points]
    return None


def told(banks, event):
    """(wave number, its own volume as a gain, its curve) of an event that plays one sound; None where it does not read."""
    body = banks.objects.get(event)
    if not body or body[0] != 4 or not body[1][0]:
        return None
    action = banks.objects.get(struct.unpack_from('<I', body[1], 1)[0])
    if not action or struct.unpack_from('<H', action[1])[0] != 0x0403:
        return None
    sound = banks.objects.get(struct.unpack_from('<I', action[1], 2)[0])
    if not sound or sound[0] != 2 or len(sound[1]) < 27:
        return None
    s = sound[1]
    wave, count = struct.unpack_from('<I', s, 5)[0], s[26]
    volume = 1.0
    for i in range(count):
        if s[27 + i] == VOLUME:
            volume = round(10 ** (struct.unpack_from('<f', s, 27 + count + 4 * i)[0] / 20), 4)
    curve = None
    for at in range(len(s) - 3):
        other = banks.objects.get(struct.unpack_from('<I', s, at)[0])
        if other and other[0] == ATTENUATION:
            curve = carry(other[1])
            break
    return (wave, volume, curve) if curve else None


def write(world, banks, decode, log=print):
    """world/sounds.json {"sounds": {event: {"file", "volume", "curve"}}} and the waves, for every event a zone places."""
    out = {}
    for event in heard(world):
        found = told(banks, event)
        rel = 'sounds/%d.wav' % found[0] if found else None
        path = rel and os.path.join(world, rel)
        if found:
            os.makedirs(os.path.dirname(path), exist_ok=True)
        data = found and not os.path.isfile(path) and banks.wave(found[0])
        if not found or (not os.path.isfile(path) and (not data or not decode(data, path))):
            log('world: the sound %08x does not read: that point is silent' % event)
            continue
        out['%08x' % event] = {'file': rel, 'volume': found[1], 'curve': found[2]}
    with open(os.path.join(world, 'sounds.json'), 'w', encoding='utf-8', newline='\n') as f:
        json.dump({'sounds': out}, f, separators=(',', ':'))


def make(romfs, world, log=print):
    """`write` from the player's files; silent points where Setup brought no decoder or the game holds no bank."""
    from moves import wwise
    exe, bank = wwise.program(), os.path.join(romfs, *BANK.split('/'))
    if not exe or not os.path.isfile(bank):
        log('world: no %s: the fountains are silent' % ('decoder for the sounds' if not exe else 'sound bank'))
        return
    with open(bank, 'rb') as f:
        banks = wwise.Banks([f.read()])
    write(world, banks, wwise.decoder([exe]), log=log)
