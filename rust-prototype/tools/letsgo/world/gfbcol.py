"""Let's Go's collision files (.gfbcol, and the same-shaped files inside an area pack): names (the collision kinds: col_wall, col_water,
...) and meshes of triangles, each triangle set carrying one of the names. Found by looking at the bytes; there is no schema."""
import struct

import numpy as np


def _u32(b, p):
    return struct.unpack_from('<I', b, p)[0]


def _field(b, o, k):
    """Where field k of the table at o lies, or None."""
    vt = o - struct.unpack_from('<i', b, o)[0]
    n = struct.unpack_from('<H', b, vt)[0]
    if vt < 0 or 4 + 2 * k >= n:
        return None
    off = struct.unpack_from('<H', b, vt + 4 + 2 * k)[0]
    return o + off if off else None


def _vec(b, p):
    t = p + _u32(b, p)
    return [t + 4 + 4 * i + _u32(b, t + 4 + 4 * i) for i in range(_u32(b, t))]


def load(b):
    """[(kind name, triangles as an (n, 3, 3) array in Let's Go units)], or None when the bytes are not such a file."""
    try:
        root = _u32(b, 0)
        f0, f2 = _field(b, root, 0), _field(b, root, 2)
        if f0 is None or f2 is None:
            return None
        names = []
        for t in _vec(b, f0):
            p = _field(b, t, 0)
            s = p + _u32(b, p) if p else None
            names.append(b[s + 4:s + 4 + _u32(b, s)].decode('latin-1') if p else '')
        out = []
        for m in _vec(b, f2):
            pp, pa, pv = _field(b, m, 0), _field(b, m, 1), _field(b, m, 2)
            if pp is None or pv is None:
                continue
            t = pv + _u32(b, pv)
            raw = b[t + 4:t + 4 + _u32(b, t)]
            stride = 12 + 4 * ((len(_vec(b, pa)) if pa else 1) - 1)        # position alone, or position and 4 bytes
            if len(raw) % stride:
                return None
            points = np.frombuffer(raw, '<f4').reshape(-1, stride // 4)[:, :3].astype(float)
            for poly in _vec(b, pp):
                pk, pi = _field(b, poly, 0), _field(b, poly, 1)
                kind = _u32(b, pk) if pk else 0
                if pi is None:
                    continue
                ti = pi + _u32(b, pi)
                count = _u32(b, ti)
                index = np.frombuffer(b[ti + 4:ti + 4 + 2 * count], '<u2').astype(int)
                if count % 3 or (len(index) and index.max() >= len(points)):
                    return None
                out.append((names[kind] if kind < len(names) else '?%d' % kind, points[index].reshape(-1, 3, 3)))
        return out
    except (struct.error, ValueError, IndexError, TypeError):
        return None
