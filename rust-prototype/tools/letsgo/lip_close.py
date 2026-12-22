"""thin-blue-line (BUG-7c8994d1): a step's face ends a little under the ground sheet that lies on it (0.02 to 0.06 on Routes 3 and 4), and a low camera sees
the sky between the two as a thin light line over the lawn. One rule for every lip: where an edge at the rim of the flat ground (no other flat triangle goes
on past it) has the top of a steep face under it, less than REACH down, a narrow strip in that face's material is laid from the edge down to the face."""
import collections
import hashlib
import json
import math
import os
import struct

import glb_stage
import harbour_rules
import low_over_walked
import scenery_kinds
import wet_rules

REACH = 0.1
NEAR = 0.03      # the face's top edge within this of the sheet's edge, seen from above


def _key(p):
    return tuple(round(c, 3) for c in p)


def _triangles(j, b, start):
    for i, m in list(low_over_walked._nodes(j)):
        for p in j['meshes'][j['nodes'][i]['mesh']]['primitives']:
            name = j['materials'][p['material']].get('name', '').split('|')[0] if 'material' in p else ''
            if 'indices' not in p or scenery_kinds.kind(name) == 'water' or scenery_kinds.standing_piece(name) is not None:
                continue
            pos = [tuple(m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3] for r in range(3))
                   for v in harbour_rules._accessor(j, b, start, p['attributes']['POSITION'])]
            idx = [r[0] for r in harbour_rules._accessor(j, b, start, p['indices'])]
            for k in range(0, len(idx) - 2, 3):
                yield p.get('material'), [pos[idx[k + n]] for n in range(3)]


def _up(t):
    ux, uy, uz = (t[1][i] - t[0][i] for i in range(3))
    vx, vy, vz = (t[2][i] - t[0][i] for i in range(3))
    n = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)
    size = math.sqrt(sum(c * c for c in n))
    return abs(n[1]) / size if size > 1e-9 else None


def _height_by(q, r, p):
    """The height of the segment q-r where it passes within NEAR of p seen from above, else None."""
    dx, dz = r[0] - q[0], r[2] - q[2]
    size = dx * dx + dz * dz
    t = max(0.0, min(1.0, ((p[0] - q[0]) * dx + (p[2] - q[2]) * dz) / size)) if size > 1e-12 else 0.0
    if math.hypot(q[0] + dx * t - p[0], q[2] + dz * t - p[2]) > NEAR:
        return None
    return q[1] + (r[1] - q[1]) * t if size > 1e-12 else max(q[1], r[1])


def strips(tris):
    """[(material of the face, a, b, foot under a, foot under b)] for the rim edges of the flat ground that stand over a face's top."""
    edges, tops = collections.Counter(), collections.defaultdict(list)
    ends = {}
    for mat, t in tris:
        up = _up(t)
        if up is None:
            continue
        if up > 0.9:
            for i in range(3):
                a, b = t[i], t[(i + 1) % 3]
                k = tuple(sorted((_key(a), _key(b))))
                edges[k] += 1
                ends[k] = (a, b)
        elif up < 0.8:      # its edges, under every cell they cross
            for i in range(3):
                a, b = t[i], t[(i + 1) % 3]
                for cx in range(int(min(a[0], b[0]) // 1), int(max(a[0], b[0]) // 1) + 1):
                    for cz in range(int(min(a[2], b[2]) // 1), int(max(a[2], b[2]) // 1) + 1):
                        for cy in range(int((min(a[1], b[1]) - REACH) // 1), int((max(a[1], b[1]) + REACH) // 1) + 1):      # and at every height it reaches: a tower's faces are not asked at its foot
                            tops[(cx, cz, cy)].append((a, b, mat))
    out = []
    for k, n in edges.items():
        if n != 1:
            continue
        a, b = ends[k]
        feet = []
        for p in (a, b, tuple((a[i] + b[i]) / 2 for i in range(3))):
            cy = int(p[1] // 1)      # only the cells within NEAR of the point: an edge that passes so near lies in one of them
            under = [(y, mat) for cx in range(int((p[0] - NEAR) // 1), int((p[0] + NEAR) // 1) + 1)
                     for cz in range(int((p[2] - NEAR) // 1), int((p[2] + NEAR) // 1) + 1) for q, r, mat in tops.get((cx, cz, cy), ())
                     for y in [_height_by(q, r, p)] if y is not None and -REACH < y - p[1] < REACH]
            if not under:
                break
            high = max(under, key=lambda u: u[0])
            feet.append((p[1] - high[0], high[1]))
        if len(feet) == 3 and max(f[0] for f in feet[:2]) > 0.005 and min(f[0] for f in feet[:2]) > -0.005:
            out.append((feet[2][1], a, b, a[1] - max(feet[0][0], 0.0) - 0.005, b[1] - max(feet[1][0], 0.0) - 0.005))
    return out


def close(path):
    """The strips laid into the file, both sides of each drawn; the number of edges."""
    j, b, start = harbour_rules._read(path)
    got = strips(list(_triangles(j, b, start)))
    return lay(path, j, b, start, got, 'lip_close')


def lay(path, j, b, start, got, name):
    """The strips `got` ([(material, a, b, foot under a, foot under b)]) as one more node `name` of the file read as (j, b, start); their number."""
    if not got:
        return 0
    b = bytearray(b)
    by_mat = collections.defaultdict(list)
    for s in got:
        by_mat[s[0]].append(s)
    prims = []
    for mat, rows in sorted(by_mat.items(), key=repr):
        pos, uv, idx = [], [], []
        for _, a, c, fa, fc in rows:
            n = len(pos)
            pos += [a, c, (c[0], fc, c[2]), (a[0], fa, a[2])]
            uv += [(a[0] + a[2], a[1]), (c[0] + c[2], c[1]), (c[0] + c[2], fc), (a[0] + a[2], fa)]
            idx += [n, n + 1, n + 2, n, n + 2, n + 3, n, n + 2, n + 1, n, n + 3, n + 2]
        attrs = {}
        for name, data, kind in (('POSITION', pos, 'VEC3'), ('NORMAL', [(0.0, 1.0, 0.0)] * len(pos), 'VEC3'), ('TEXCOORD_0', uv, 'VEC2')):
            j['accessors'].append(dict(type=kind, componentType=5126))
            like = len(j['accessors']) - 1
            attrs[name] = wet_rules._append(j, b, start, data, like)
        j['accessors'][attrs['POSITION']].update(min=[min(c) for c in zip(*pos)], max=[max(c) for c in zip(*pos)])
        prim = dict(attributes=attrs, indices=wet_rules._append(j, b, start, [(v,) for v in idx], None, indices=True), mode=4)
        if mat is not None:
            prim['material'] = mat
        prims.append(prim)
    j['meshes'].append(dict(primitives=prims))
    j['nodes'].append(dict(name=name, mesh=len(j['meshes']) - 1))
    j['scenes'][j.get('scene', 0)]['nodes'].append(len(j['nodes']) - 1)
    b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
    j['buffers'][0]['byteLength'] = len(b) - start
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    binary = bytes(b[start:])
    head = struct.pack('<II', len(js), 0x4E4F534A) + js
    glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(binary)) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return len(got)


def apply(out, mid, entry, log=print):
    """Every lip of the map's files closed; the rewritten files' hashes are set in `entry`. True when a file changed."""
    n = 0
    for e in entry['scenes']:
        f = os.path.join(out, e['path'].split('/')[-1])
        got = close(f) if glb_stage.read(f)[:4] == b'glTF' else 0
        if got:
            with open(f, 'rb') as fh:
                e['sha256'] = hashlib.sha256(fh.read()).hexdigest()
        n += got
    if n:
        log('%s: %d lip edge(s) of the ground closed to the face under them' % (mid, n))
    return bool(n)
