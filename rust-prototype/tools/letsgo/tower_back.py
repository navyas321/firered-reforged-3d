"""far-building-blank (BUG-e991f161, D-1367): a tower whose back faces a map one walks wears the window rows of its own side. Let's Go's camera never shows the
north face of Saffron's Silph Co.; ours does, from Route 5, and it was a blank grey block.

Tiles throughout; a placed building's file carries them through its `letsgo_root` node."""
import math
import struct

import scene_fit
import scene_ground

TOWER = 9.0       # a building this high from its own foot is a tower
PLANE = 0.15      # triangles this near a plane lie in it
PROUD = 0.01      # the copy stands this far proud of the back wall


def _normal(t):
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = [v[:3] for v in t]
    n = ((by - ay) * (cz - az) - (bz - az) * (cy - ay), (bz - az) * (cx - ax) - (bx - ax) * (cz - az), (bx - ax) * (cy - ay) - (by - ay) * (cx - ax))
    size = math.sqrt(sum(c * c for c in n))
    return (tuple(c / size for c in n), size / 2.0) if size > 1e-12 else (None, 0.0)


def _parts(path):
    j, blob = scene_ground._read(path)
    root = next((n for n in j['nodes'] if n.get('name') == 'letsgo_root'), None)
    if root is None:
        return j, blob, None, []
    tx, _, tz = root.get('translation', [0.0, 0.0, 0.0])
    sc = root.get('scale', [1.0])[0]
    out, body = [], bytes(blob)
    for mesh in j['meshes']:
        for prim in mesh['primitives']:
            attrs = prim['attributes']
            keys = ['POSITION'] + [k for k in sorted(attrs) if k != 'POSITION']
            cols = {k: scene_fit._accessor(j, body, attrs[k]) for k in keys}
            widths = [len(cols[k][0]) for k in keys]
            verts = [[c for k in keys for c in cols[k][i]] for i in range(len(cols['POSITION']))]
            for v in verts:
                v[0], v[1], v[2] = tx + sc * v[0], sc * v[1], tz + sc * v[2]
            idx = [i[0] for i in scene_fit._accessor(j, body, prim['indices'])] if 'indices' in prim else list(range(len(verts)))
            out.append((prim, keys, widths, verts, idx, j.get('materials', [{}])[prim.get('material', 0)].get('name', '')))
    return j, blob, (tx, tz, sc), out


def seen_from_the_north(mid, maps, piece_of):
    """Whether a map one walks lies to the north of `mid`, or of a piece of it the game draws from outside (saffron_connection, under Route 5)."""
    seen = [mid] + [piece for piece, town in piece_of.items() if town == mid]
    return any(c['direction'] == 'up' for m in seen for c in maps.get(m, {}).get('connections', []))


def _window(name):
    return 'window' in name.lower()


def _faces(parts, axis):
    """(plane, part index, the triangle's corner indices, area, is window) for every triangle facing the negative side of `axis` (0 west, 2 north)."""
    out = []
    for p, (_, _, _, verts, idx, mat) in enumerate(parts):
        for t in range(0, len(idx) - 2, 3):
            tri = [verts[i] for i in idx[t:t + 3]]
            n, area = _normal(tri)
            if n and n[axis] < -0.9:
                out.append((sum(v[axis] for v in tri) / 3.0, p, idx[t:t + 3], area, _window(mat)))
    return out


def _main_plane(faces, windows):
    """The plane holding the most area (of windows only, or of walls only)."""
    mine = [f for f in faces if f[4] == windows]
    if not mine:
        return None
    return max((f[0] for f in mine), key=lambda c: sum(f[3] for f in mine if abs(f[0] - c) <= PLANE))


def dress(path, log=print, name=''):
    """The tower of `path`: its back (the north plane holding the most wall) has no window in it while its west side has window rows. The side's panel (window
    rows and the wall between them) is copied onto the back, as many times as fit its width. True when the file was changed."""
    j, blob, root, parts = _parts(path)
    if not parts or max(v[1] for p in parts for v in p[3]) - min(v[1] for p in parts for v in p[3]) < TOWER:      # its own height, not the hill's it stands on
        return False
    west, north = _faces(parts, 0), _faces(parts, 2)
    xw, zn = _main_plane(west, True), _main_plane(north, False)
    if xw is None or zn is None or any(f[4] and abs(f[0] - zn) <= PLANE for f in north):
        return False
    back = [parts[f[1]][3][i] for f in north if abs(f[0] - zn) <= PLANE for i in f[2]]
    bx0, bx1 = min(v[0] for v in back), max(v[0] for v in back)
    panel = [f for f in west if abs(f[0] - xw) <= PLANE]
    corners = [parts[f[1]][3][i] for f in panel if f[4] for i in f[2]]
    z0, z1 = min(v[2] for v in corners), max(v[2] for v in corners)
    panel = [f for f in panel if all(z0 - PLANE <= parts[f[1]][3][i][2] <= z1 + PLANE for i in f[2])]      # the windows and the wall between them
    if z1 - z0 < 0.1 or bx1 - bx0 < 0.1:
        return False
    times = max(1, round((bx1 - bx0) / (z1 - z0)))
    wide = (bx1 - bx0) / times
    tx, tz, sc = root
    for p, (prim, keys, widths, verts, idx, _) in enumerate(parts):
        mine = [f for f in panel if f[1] == p]
        if not mine:
            continue
        new, out_idx = [list(v) for v in verts], list(idx)
        for f in mine:
            for k in range(times):
                for i in f[2]:
                    v = verts[i]
                    c = list(v)      # a quarter turn: what faced west faces north
                    c[0], c[2] = bx0 + (k + 1) * wide - (v[2] - z0) / (z1 - z0) * wide, zn + (v[0] - xw) - PROUD
                    if 'NORMAL' in keys:
                        at = sum(widths[:keys.index('NORMAL')])
                        c[at], c[at + 2] = -v[at + 2], v[at]
                    out_idx.append(len(new))
                    new.append(c)
        for v in new:
            v[0], v[1], v[2] = (v[0] - tx) / sc, v[1] / sc, (v[2] - tz) / sc
        pos = 0
        for k, wd in zip(keys, widths):
            raw = b''.join(struct.pack('<%df' % wd, *v[pos:pos + wd]) for v in new)
            mm = ([min(v[c] for v in new) for c in range(3)], [max(v[c] for v in new) for c in range(3)]) if k == 'POSITION' else None
            prim['attributes'][k] = scene_ground._add(j, blob, raw, {2: 'VEC2', 3: 'VEC3', 4: 'VEC4'}[wd], 5126, 34962, len(new), mm)
            pos += wd
        prim['indices'] = scene_ground._add(j, blob, struct.pack('<%dI' % len(out_idx), *out_idx), 'SCALAR', 5125, 34963, len(out_idx))
    scene_ground._write(path, j, blob)
    log(f'tower_back: {name}: the side\'s window rows on the plain back, {times} time(s) (BUG-e991f161)')
    return True
