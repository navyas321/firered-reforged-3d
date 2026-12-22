"""black-pieces-in-the-sea (BUG-d0f4ae90): Let's Go's sea rocks stand so low that over FireRed's water many show only their tips, black pieces and sticks on the
sheet. One rule for every rock body (the triangles of a sea-rock material that touch each other), judged by the cell under its middle and by how much of its
height shows over the water there: a body showing less than SHOWS of it goes where FireRed has open water (or past the map), and where FireRed has a rock it is
raised to stand on the water whole. A body that shows more, and one over walked ground, stays as it is."""
import copy
import hashlib
import json
import os
import struct

import area_rules
import glb_stage
import harbour_rules
import low_over_walked
import wet_rules

SHOWS = 0.25
SEA = -0.5
FOOT = 0.05      # a raised rock's foot this far under the water


def _rock(j, p):
    return 'material' in p and j['materials'][p['material']].get('name', '').split('|')[0].startswith('searock')


def _levels(files):
    """{cell: the level of the water sheet the files draw over it}."""
    out = {}
    for f in files:
        for t in wet_rules._body_triangles(f):
            c = area_rules.cell_of(sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3)
            y = sum(v[1] for v in t) / 3
            out[c] = min(out.get(c, y), y)
    return out


def rocks_of(path, fm, levels):
    """The file rewritten by the rule; (bodies taken, bodies raised)."""
    tiles = fm['tiles']
    j, b, start = harbour_rules._read(path)
    if not any(_rock(j, p) for m in j['meshes'] for p in m['primitives']):
        return 0, 0
    b = bytearray(b)
    parts, par = [], {}

    def find(a):
        while par.setdefault(a, a) != a:
            par[a] = par[par[a]]
            a = par[a]
        return a

    for i, m in list(low_over_walked._nodes(j)):
        for n, p in enumerate(j['meshes'][j['nodes'][i]['mesh']]['primitives']):
            if 'indices' not in p or not _rock(j, p):
                continue
            local = [tuple(v) for v in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
            world = [tuple(m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3] for r in range(3)) for v in local]
            idx = [r[0] for r in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
            tris = [idx[k:k + 3] for k in range(0, len(idx) - 2, 3)]
            keys = [[tuple(round(c, 2) for c in world[v]) for v in t] for t in tris]
            for k in keys:
                for q in k[1:]:
                    par[find(q)] = find(k[0])
            parts.append((i, n, m, local, world, tris, keys))
    bodies = {}
    for part in parts:
        for t, k in zip(part[5], part[6]):
            bodies.setdefault(find(k[0]), []).extend(part[4][v] for v in t)
    w, h = len(tiles[0]), len(tiles)
    firered = area_rules.sea_rocks(fm) if fm.get('cells') else []      # the rocks FireRed draws in this sea, each at the corner of its four cells
    drop, lift = set(), {}
    for key, pts in bodies.items():
        xs, ys, zs = zip(*pts)
        if max(xs) == min(xs) and max(zs) == min(zs):      # the point left of a body already taken
            continue
        cell = area_rules.cell_of((min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2)
        inside = 0 <= cell[0] < w and 0 <= cell[1] < h
        ch = tiles[cell[1]][cell[0]] if inside else 'W'
        mx, mz = (min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2
        if any(abs(mx - x) <= 1.0 and abs(mz - z) <= 1.0 for x, z in firered):
            ch = 'X'
        if ch not in 'WX':
            continue
        level = levels.get(cell, SEA)
        if max(ys) - level >= SHOWS * (max(ys) - min(ys)):
            continue
        if ch == 'W':
            drop.add(key)
        elif min(ys) < level - FOOT:
            lift[key] = level - FOOT - min(ys)
    if not drop and not lift:
        return 0, 0
    done = {}
    for i, n, m, local, world, tris, keys in parts:
        kept = [t for t, k in zip(tris, keys) if find(k[0]) not in drop]
        up = {v: lift[find(k[0])] for t, k in zip(tris, keys) if find(k[0]) in lift for v in t}
        if len(kept) == len(tris) and not up:
            continue
        if i not in done:      # the node's own copy of its mesh: another node's rock of the same model is judged by itself
            j['meshes'].append(copy.deepcopy(j['meshes'][j['nodes'][i]['mesh']]))
            done[i] = len(j['meshes']) - 1
            j['nodes'][i]['mesh'] = done[i]
        p = j['meshes'][done[i]]['primitives'][n]
        if len(kept) < len(tris):
            p['indices'] = wet_rules._append(j, b, start, [(v,) for t in (kept or [[tris[0][0]] * 3]) for v in t], p['indices'], indices=True)
        if up:
            moved = [(v[0], v[1] + up.get(at, 0.0) / m[1][1], v[2]) for at, v in enumerate(local)]
            a = wet_rules._append(j, b, start, moved, p['attributes']['POSITION'])
            j['accessors'][a].update(min=[min(c) for c in zip(*moved)], max=[max(c) for c in zip(*moved)])
            p['attributes'] = dict(p['attributes'], POSITION=a)
    b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
    j['buffers'][0]['byteLength'] = len(b) - start
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    binary = bytes(b[start:])
    head = struct.pack('<II', len(js), 0x4E4F534A) + js
    glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(binary)) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return len(drop), len(lift)


def apply(out, mid, fm, entry, log=print):
    """The rule on every scenery file of the map's manifest `entry`; the rewritten files' hashes are set in it. True when a file changed."""
    held = [(e, os.path.join(out, e['path'].split('/')[-1])) for e in entry['scenes']]
    held = [(e, f) for e, f in held if glb_stage.read(f)[:4] == b'glTF']
    files = [f for _, f in held]
    levels = _levels(files)
    taken = raised = 0
    for e, f in held:
        t, r = rocks_of(f, fm, levels)
        if t or r:
            with open(f, 'rb') as fh:
                e['sha256'] = hashlib.sha256(fh.read()).hexdigest()
        taken, raised = taken + t, raised + r
    if taken or raised:
        log('%s: sea rocks: %d body(ies) that showed only a tip taken off open water, %d raised to stand whole on a rock cell' % (mid, taken, raised))
    return bool(taken or raised)
