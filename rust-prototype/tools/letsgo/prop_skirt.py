"""A prop that hangs over sloping ground is closed down to it (BUG-3ef82d8b part 3, the Saffron connection's planter).

Let's Go sets a column, a flowerbed, a stone, a rock or a block level on its own ground. Where the importer's ground is a slope (the game's ramp in place of the model's
stairs) one end of the piece floats: the planter on Saffron's connection hangs 0.4 over the ramp at its north end. This step lays a wall from the lower edge of such a
piece down to the ground, in the piece's own material, made by `riser_skirt.write_skirt` (the skirt of an open rim: one face maker).

A PIECE is the triangles of one node of one made scene of a kind in PROP_MATERIALS, joined at their corners and by touching boxes. Its FOOT is the corners with nothing of the piece lower beside them. It is
closed when part of the foot hangs HANG or more over the ground under it and part of it does not: a piece that hangs on every side (a lamp on a wall, a balcony box) is no
foot and is left. Each lower edge of the piece (an edge of one triangle only, both corners in the foot) that hangs more than TOUCH gets a face from the edge down to the
lower of the ground at its two ends. Fences, signs, grass, a ship's parts and a house's parts are none of these kinds and stay as they are."""
import collections
import hashlib
import json
import math
import os
import re
import struct

import riser_skirt
import scenery_kinds
import terrain
import wet_rules

PROP_FILE = '%s_propskirt.glb'
PROP_MATERIALS = re.compile(r'^(column|flowerbed|flower0|bm_flower|stone0|rock0|block0)')
HANG = 0.35         # tiles: part of the foot this far over the ground makes the piece one to close
FOOT_BAND = 0.05    # a corner is a foot when no corner of the piece within NEAR lies more than this under it
NEAR = 0.3          # tiles
TOUCH = 0.05        # a lower edge hanging no more than this over the ground gets no face
BELOW = 0.02        # the face ends this far under the ground (the ground hides it)
JOIN = 0.05         # tiles: sheets of one node whose boxes come this near are one piece
MIN_SPAN = 0.6      # tiles: a piece smaller than this is a sprig, not a box (the model's loose flowers)
MAX_SPAN = 6.0      # a piece wider than this (tiles) is no prop; nor one higher than MAX_HIGH
MAX_HIGH = 5.0
SKIP_FILES = ('_doors', '_water', '_foam', '_bed', '_bank', '_wet', '_fills', '_skirt', '_propskirt')


def _key(v):
    return (round(v[0], 3), round(v[1], 3), round(v[2], 3))


def pieces_of(faces):
    """[[(full material, tri, uv)]]: the faces of the kinds in PROP_MATERIALS, node by node, joined into pieces. The model's own planter is 240 triangles in
    a hundred sheets that share no corner, so a piece is the faces joined at their corners AND the sheets whose boxes touch (within JOIN tiles)."""
    by_node = collections.defaultdict(list)
    for full, t, uv, node in faces:
        if PROP_MATERIALS.match(full.split('|')[0]):
            by_node[node].append((full, t, uv))
    out = []
    for L in by_node.values():
        parent = {}

        def find(a):
            while parent.setdefault(a, a) != a:
                parent[a] = parent[parent[a]]
                a = parent[a]
            return a
        for _, t, _ in L:
            a, b, c = (_key(v) for v in t)
            parent[find(a)] = find(b)
            parent[find(b)] = find(c)
        sheets = collections.defaultdict(list)
        for f in L:
            sheets[find(_key(f[1][0]))].append(f)
        names = list(sheets)
        box = {}
        for k in names:
            vs = [v for _, t, _ in sheets[k] for v in t]
            box[k] = [min(v[i] for v in vs) - JOIN for i in range(3)] + [max(v[i] for v in vs) + JOIN for i in range(3)]
        cells = collections.defaultdict(list)
        for k in names:
            b = box[k]
            for cx in range(int(math.floor(b[0])), int(math.floor(b[3])) + 1):
                for cz in range(int(math.floor(b[2])), int(math.floor(b[5])) + 1):
                    cells[(cx, cz)].append(k)
        for ks in cells.values():
            for i, k in enumerate(ks):
                for k2 in ks[i + 1:]:
                    a, b = box[k], box[k2]
                    if all(a[d] <= b[d + 3] and b[d] <= a[d + 3] for d in range(3)):
                        parent[find(k)] = find(k2)
        comp = collections.defaultdict(list)
        for k in names:
            comp[find(k)].extend(sheets[k])
        out.extend(comp.values())
    return out


def plan_piece(piece, ground):
    """The faces that close one piece down to `ground(x, z)`: [(a, b, top_a, top_b, bottom, n, s0, s1)] ([] when it is left alone)."""
    vs = [v for _, t, _ in piece for v in t]
    ys = [v[1] for v in vs]
    y0 = min(ys)
    xs, zs = [v[0] for v in vs], [v[2] for v in vs]
    span = max(max(xs) - min(xs), max(zs) - min(zs))
    if span > MAX_SPAN or span < MIN_SPAN or max(ys) - y0 > MAX_HIGH:
        return []
    # the foot: the corners with nothing of the piece lower within NEAR tiles (a planter that steps up with the model's stairs has a foot at every step)
    cell = collections.defaultdict(list)
    for v in vs:
        cell[(int(math.floor(v[0] / NEAR)), int(math.floor(v[2] / NEAR)))].append(v)

    def lowest(v):
        cx, cz = int(math.floor(v[0] / NEAR)), int(math.floor(v[2] / NEAR))
        return not any(w[1] < v[1] - FOOT_BAND and math.hypot(w[0] - v[0], w[2] - v[2]) < NEAR for i in (-1, 0, 1) for j in (-1, 0, 1) for w in cell.get((cx + i, cz + j), ()))
    foot = {_key(v) for v in vs if lowest(v)}
    gap = {k: k[1] - ground(k[0], k[2]) for k in foot}
    if max(gap.values()) < HANG or min(gap.values()) >= HANG:
        return []
    uses = collections.Counter()
    for _, t, _ in piece:
        k = [_key(v) for v in t]
        if all(c in foot for c in k):
            continue                                    # the piece's own underside: its edges are no edge of a wall
        for a, b in ((0, 1), (1, 2), (2, 0)):
            uses[frozenset((k[a], k[b]))] += 1
    cx, cz = sum(xs) / len(xs), sum(zs) / len(zs)
    faces = []
    for e, n_uses in uses.items():
        if n_uses != 1 or len(e) != 2:
            continue
        a, b = sorted(e)
        if a not in foot or b not in foot or max(gap[a], gap[b]) <= TOUCH:
            continue
        length = math.hypot(b[0] - a[0], b[2] - a[2])
        if length < 1e-6:
            continue
        n = ((b[2] - a[2]) / length, -(b[0] - a[0]) / length)
        if n[0] * ((a[0] + b[0]) / 2 - cx) + n[1] * ((a[2] + b[2]) / 2 - cz) < 0:
            n = (-n[0], -n[1])
        bottom = min(ground(a[0], a[2]), ground(b[0], b[2])) - BELOW
        faces.append(((a[0], a[2]), (b[0], b[2]), a[1], b[1], bottom, n, 0.0, length))
    return faces


def _rate(piece, full):
    r = []
    for f, t, uv in piece:
        if f != full or uv is None:
            continue
        for a, b in ((0, 1), (1, 2), (2, 0)):
            d = math.dist(t[a], t[b])
            if d > 0:
                r.append(math.dist(uv[a], uv[b]) / d)
    r.sort()
    return r[len(r) // 2] if r else 1.0 / wet_rules.SIDE_UV


def apply(out, mid, fm, log=print):
    """The step on one map of `out`: `<map>_propskirt.glb` and its scenery.json entry (wet_rules.MANIFEST). A cave, a map on FireRed's own ground and a map that
    already names the file are left. True when a file was written."""
    import stand_in
    mpath = os.path.join(out, wet_rules.MANIFEST)
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest[mid]
    if any(os.path.basename(e['path']) == PROP_FILE % mid for e in entry['scenes']) or riser_skirt.left_alone(entry, fm):
        return False
    hpath = os.path.join(out, mid + '_height.json')
    if not os.path.exists(hpath):
        return False
    hj = json.load(open(hpath, encoding='utf-8'))

    def ground(x, z):
        return terrain.sample(hj['res'], hj['grid'], x, z)
    groups = collections.OrderedDict()
    closed = 0
    for e in entry['scenes']:
        f = os.path.join(out, os.path.basename(e['path']))
        if not os.path.exists(f) or e.get('fills') or e.get('doors') or not f.endswith('.glb') or any(f.endswith(k + '.glb') for k in SKIP_FILES):
            continue
        try:
            faces = stand_in.glb_faces(f, detail=True)
        except (struct.error, ValueError, KeyError):
            continue
        for piece in pieces_of(faces):
            got = plan_piece(piece, ground)
            if got:
                closed += 1
                full = max(set(p[0] for p in piece), key=lambda m: sum(1 for p in piece if p[0] == m))
                groups.setdefault((f, full), []).append((got, _rate(piece, full)))
    if not groups:
        return False
    parts = [((f, full), [face for fs, _ in lst for face in fs], sorted(r for _, r in lst)[len(lst) // 2]) for (f, full), lst in groups.items()]
    dst = os.path.join(out, PROP_FILE % mid)
    info = riser_skirt.write_skirt(dst, parts)
    entry['scenes'].append(dict(path='letsgo/%s' % (PROP_FILE % mid),
                                source='a column, flowerbed, stone, rock or block that hangs over sloping ground: a wall from its lower edge down to the ground',
                                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
    json.dump(manifest, open(mpath, 'w', encoding='utf-8'), indent=1)
    log('%s: %d piece(s) closed down to the ground' % (mid, closed))
    return True
