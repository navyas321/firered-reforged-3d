"""A door's motion file made by hand, for the tests of the world's maker: its two leaves' tracks."""
import math
import struct


def build(root):
    """A FlatBuffer from nested dicts {slot: (kind, value)}: ('I', n) ('B', n) ('fff', (x, y, z)) inline; ('str', s) ('tab', dict) ('tabs', [dict])
    ('vech', [n]) ('vec3', [(x, y, z)]) ('vec6', [(a, b, c)]) by offset (written after their table, so every offset points forward)."""
    buf = bytearray(4)

    def align(n):
        while len(buf) % n:
            buf.append(0)

    def table(spec):
        align(4)
        size = {'I': 4, 'B': 1, 'fff': 12}
        fields, pos = {}, 4
        for slot in sorted(spec):
            k = spec[slot][0]
            n = size.get(k, 4)
            a = min(n, 4)
            pos = (pos + a - 1) // a * a
            fields[slot] = pos
            pos += n
        pos = (pos + 3) // 4 * 4
        nslots = max(spec) + 1 if spec else 0
        vt = len(buf)
        buf.extend(struct.pack('<HH', 4 + 2 * nslots, pos))
        for s in range(nslots):
            buf.extend(struct.pack('<H', fields.get(s, 0)))
        align(4)
        tp = len(buf)
        buf.extend(struct.pack('<i', tp - vt))
        buf.extend(bytes(pos - 4))
        refs = []
        for slot, (k, v) in spec.items():
            at = tp + fields[slot]
            if k == 'I':
                struct.pack_into('<I', buf, at, v)
            elif k == 'B':
                buf[at] = v
            elif k == 'fff':
                struct.pack_into('<fff', buf, at, *v)
            else:
                refs.append((at, k, v))
        for at, k, v in refs:
            align(4)
            target = len(buf)
            if k == 'str':
                b = v.encode()
                buf.extend(struct.pack('<I', len(b)) + b + b'\0')
            elif k == 'vec3':
                buf.extend(struct.pack('<I', len(v)) + b''.join(struct.pack('<fff', *x) for x in v))
            elif k == 'vec6':
                buf.extend(struct.pack('<I', len(v)) + b''.join(struct.pack('<HHH', *x) for x in v))
            elif k == 'vech':
                buf.extend(struct.pack('<I', len(v)) + struct.pack('<%dH' % len(v), *v))
            elif k == 'tab':
                struct.pack_into('<I', buf, at, table(v) - at)
                continue
            elif k == 'tabs':
                buf.extend(struct.pack('<I', len(v)) + bytes(4 * len(v)))
                struct.pack_into('<I', buf, at, target - at)
                for i, child in enumerate(v):
                    slot_at = target + 4 + 4 * i
                    align(4)
                    struct.pack_into('<I', buf, slot_at, table(child) - slot_at)
                continue
            struct.pack_into('<I', buf, at, target - at)
        return tp

    rp = table(root)
    struct.pack_into('<I', buf, 0, rp)
    return bytes(buf)


MAXV = 1 / (0x399E * math.sqrt(2.0))


def packed_yaw(angle):
    """The three ushorts gfbanm.packed_quat reads as a turn of `angle` radians about y (the form with w the rebuilt component)."""
    y, w = math.sin(angle / 2), math.cos(angle / 2)
    sign = 1 if w >= 0 else -1
    pack = lambda v: ((1 << 14) | v) if v >= 0 else v + 0x4000
    num = (pack(0) << 30) | (pack(round(sign * y / MAXV)) << 15) | pack(0)
    cq = (num << 3) | 3 | (0 if sign > 0 else 4)
    return (cq & 0xFFFF, (cq >> 16) & 0xFFFF, (cq >> 32) & 0xFFFF)


def rot_track(frames, angles):
    return {3: ('B', 3), 4: ('tab', {0: ('vech', frames), 1: ('vec6', [packed_yaw(a) for a in angles])})}


def trans_track(frames, points):
    return {5: ('B', 3), 6: ('tab', {0: ('vech', frames), 1: ('vec3', points)})}


def fixed_trans(point):
    return {5: ('B', 1), 6: ('tab', {0: ('fff', point)})}


def clip(bones, frames=11):
    """A motion file of `frames` frames at 30 a second; `bones` = [(name, {the bone's track fields})]."""
    return build({0: ('tab', {1: ('I', frames), 2: ('I', 30)}),
                  1: ('tab', {0: ('tabs', [{0: ('str', n), **tracks} for n, tracks in bones])})})
