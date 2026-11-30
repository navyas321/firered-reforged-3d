"""SF-2: where each Let's Go area model lies on FireRed's grid (its root), found by rule and kept as data.

usage: python register_areas.py <Let's Go RomFS root> [--check]
Reads the models named in letsgo_roots.json (which model draws which FireRed map), finds each one's root and band, and
writes the table back (with --check it only compares with the table, within a quarter cell, and exits 1 on a
difference). Nothing of the Let's Go files is written: the table holds names and numbers measured from them.

The rule, at 100 Let's Go units to a FireRed cell:
1. Registration: every model is laid on its map where its standing geometry best covers FireRed's blocking cells and
   least covers the cells one walks on: score = share of blocking cells covered - share of walkable cells covered (a
   cell is covered when half its 4 x 4 samples are). In a cave a cell with no floor counts as covered too.
2. Doors: where the model's doors pair with FireRed's entries (within 3 cells of the registered place), the doors
   decide: the root moves by the median of the moves that bring each door onto its entry (repeated once).
3. Frames: the models of one Let's Go area folder share a frame. Its anchor is the model with the most doors paired
   (ties: the first in the table's order); every other model of the frame whose map is joined to an already placed
   one by FireRed's connections gets its root by that chain (as Route 1 from Pallet Town). A model the chain does not
   reach keeps its own (doors, else registration).
4. Bands: a map drawn by several models is cut in strips of 10 cells along its length; each strip goes to the model
   that scores best on it, and a model also reaches into a neighbouring strip of another's where it scores at least
   BAND_REACH there. The seam is the middle of the overlap (SF-3).
"""
import json
import math
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gfpak, gfbmdl, scenery_kinds  # noqa: E402
from gf2glb import decode_vertices  # noqa: E402

TABLE = os.path.join(HERE, 'letsgo_roots.json')
SCALE = 0.01          # Let's Go units to a FireRed cell
Q = 25.0              # raster step in model units: 4 x 4 samples per cell (world_fit.SUB)
HIGH = 25.0           # standing: more than a quarter cell above the ground (world_fit.HIGH)
PAIR = 3.0            # a door pairs with an entry within 3 cells (world_fit.fit_moves)
STRIP = 10
BAND_REACH = 0.2
TOLERANCE = 0.25      # a quarter cell


def world():
    path = os.environ.get('FIRERED_WORLD_JSON') or os.path.join(HERE, '..', '..', 'data', 'world.json')
    return {m['id']: m for m in json.load(open(path, encoding='utf-8'))['maps']}


def load_model(romfs, area, name):
    """The area model (the largest entry of its pack, as import_letsgo_field.py reads it)."""
    files = gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', area, name + '.gfpak'))
    return gfbmdl.load(max(files, key=lambda f: len(f[1]))[1])


def materials(m):
    return sorted({m['materials'][p['material']]['name'] or '' for g in m['groups'] for p in m['meshes'][g['mesh']]['polys']})


def is_cave(fm, m):
    """SF-10: a cave is a map nothing joins to by a FireRed connection whose model has no tree."""
    return not fm['connections'] and not any(scenery_kinds.kind(n) == 'tree' for n in materials(m))


def triangles(m):
    """[(material name, node path, 3 x 3 array in model units)]."""
    import world_fit
    out = []
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode_vertices(mesh)
        P = np.array([p[:3] for p in cols[0]], dtype=np.float64)
        path = world_fit.bone_path(m, grp['bone'])
        for poly in mesh['polys']:
            name = m['materials'][poly['material']]['name'] or ''
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                out.append((name, path, P[[f[t], f[t + 1], f[t + 2]]]))
    return out


def _fill(a, valid):
    a = a.copy()
    H, W = a.shape
    for i in range(W):
        v = np.where(valid[:, i])[0]
        if len(v):
            for j in np.where(~valid[:, i])[0]:
                a[j, i] = a[v[np.argmin(np.abs(v - j))], i]
    ok = np.array([valid[:, i].any() for i in range(W)])
    for j in range(H):
        v = np.where(ok)[0]
        for i in np.where(~ok)[0]:
            a[j, i] = a[j, v[np.argmin(np.abs(v - i))]] if len(v) else 0
    return a


def raster(m, cave):
    """Top-down raster of a model at Q units: ground height (holes filled), floor (where it has ground), block (standing
    geometry: SF-5's kinds standing more than HIGH above the ground), water, walk (things one walks through)."""
    tris = triangles(m)
    allp = np.concatenate([t[2] for t in tris])
    x0 = math.floor(allp[:, 0].min() / 100) * 100.0 - 100
    z0 = math.floor(allp[:, 2].min() / 100) * 100.0 - 100
    W = int((allp[:, 0].max() - x0) / Q) + 8
    H = int((allp[:, 2].max() - z0) / Q) + 8

    def cells(tp):
        xs = (tp[:, 0] - x0) / Q - 0.5
        zs = (tp[:, 2] - z0) / Q - 0.5
        a0, b0 = max(0, int(math.floor(xs.min()))), min(W - 1, int(math.ceil(xs.max())))
        c0, d0 = max(0, int(math.floor(zs.min()))), min(H - 1, int(math.ceil(zs.max())))
        if a0 > b0 or c0 > d0:
            return None
        d = (zs[1] - zs[2]) * (xs[0] - xs[2]) + (xs[2] - xs[1]) * (zs[0] - zs[2])
        if abs(d) < 1e-9:
            return None
        I, J = np.meshgrid(np.arange(a0, b0 + 1), np.arange(c0, d0 + 1))
        l1 = ((zs[1] - zs[2]) * (I - xs[2]) + (xs[2] - xs[1]) * (J - zs[2])) / d
        l2 = ((zs[2] - zs[0]) * (I - xs[2]) + (xs[0] - xs[2]) * (J - zs[2])) / d
        l3 = 1 - l1 - l2
        ok = (l1 >= -1e-4) & (l2 >= -1e-4) & (l3 >= -1e-4)
        if not ok.any():
            return None
        y = l1 * tp[0, 1] + l2 * tp[1, 1] + l3 * tp[2, 1]
        return J[ok], I[ok], y[ok]

    ground = np.full((H, W), -1e9)
    for name, _, tp in tris:
        if scenery_kinds.is_ground(name, cave):
            c = cells(tp)
            if c is not None:
                np.maximum.at(ground, (c[0], c[1]), c[2])
    valid = ground > -1e8
    g = _fill(ground, valid)
    layers = {k: np.zeros((H, W), dtype=bool) for k in ('block', 'water', 'walk')}
    for name, _, tp in tris:
        k = scenery_kinds.kind(name)
        if k == 'water' or k == 'walk':
            c = cells(tp)
            if c is not None:
                layers[k][c[0], c[1]] = True
            continue
        if not scenery_kinds.is_standing(name, cave):
            continue
        cx, cz = tp[:, 0].mean(), tp[:, 2].mean()
        gi, gj = min(max(int((cx - x0) / Q), 0), W - 1), min(max(int((cz - z0) / Q), 0), H - 1)
        if tp[:, 1].max() - g[gj, gi] > HIGH:
            c = cells(tp)
            if c is not None:
                layers['block'][c[0], c[1]] = True
    if cave:
        layers['block'] |= ~valid
    return dict(x0=x0, z0=z0, ground=g, floor=valid, **layers)


SUBS = np.array([(a + 0.5) / 4 - 0.5 for a in range(4)])


def shares(r, tx, tz, w, h, layers, cols=None, rows=None):
    """Share (0..1) of each cell's 4 x 4 samples in each layer, for the model laid at root (tx, tz)."""
    I = (np.arange(w)[:, None] + SUBS[None, :]).reshape(-1)
    J = (np.arange(h)[:, None] + SUBS[None, :]).reshape(-1)
    xi = np.floor(((I - tx) / SCALE - r['x0']) / Q).astype(int)
    zi = np.floor(((J - tz) / SCALE - r['z0']) / Q).astype(int)
    H_, W_ = r['block'].shape
    okx = (xi >= 0) & (xi < W_)
    okz = (zi >= 0) & (zi < H_)
    xi, zi = np.clip(xi, 0, W_ - 1), np.clip(zi, 0, H_ - 1)
    out = {}
    for L in layers:
        a = r[L][np.ix_(zi, xi)] & okz[:, None] & okx[None, :]
        out[L] = a.reshape(h, 4, w, 4).sum(axis=(1, 3)) / 16.0
    return out


def classes(fm):
    return np.array([list(row) for row in fm['tiles']])


def score(r, fm, root, cave, region=None):
    """Registration score of a model laid at root on a map (or on a region (x0, x1, z0, z1) of it)."""
    c = classes(fm)
    h, w = c.shape
    sh = shares(r, root[0], root[1], w, h, ['block', 'floor'])
    blk = sh['block'] >= 0.5
    if cave:
        blk = blk | (sh['floor'] < 0.5)
    X = c == 'X'
    walk = np.isin(c, list('.pg'))
    if region is not None:
        m = np.zeros_like(X)
        m[region[2]:region[3], region[0]:region[1]] = True
        X, walk = X & m, walk & m
    nX, nW = max(int(X.sum()), 1), max(int(walk.sum()), 1)
    return float((blk & X).sum() / nX - (blk & walk).sum() / nW)


def search(r, fm, cave):
    """The best root over every place where the model and the map overlap (on each axis the smaller lies within the
    larger, 3 cells of slack), at 1 cell, then at a quarter cell round the best."""
    ys, xs = np.where(r['floor'])
    mx0, mx1 = (xs.min() * Q + r['x0']) * SCALE, ((xs.max() + 1) * Q + r['x0']) * SCALE
    mz0, mz1 = (ys.min() * Q + r['z0']) * SCALE, ((ys.max() + 1) * Q + r['z0']) * SCALE
    w, h = len(fm['tiles'][0]), len(fm['tiles'])

    def span(a0, a1, n):
        # root t places model coordinate a at map coordinate a + t; map spans -0.5 .. n - 0.5
        lo, hi = sorted((-0.5 - a0, n - 0.5 - a1))
        return lo - 3, hi + 3
    tx0, tx1 = span(mx0, mx1, w)
    tz0, tz1 = span(mz0, mz1, h)
    best = None
    for tx in np.arange(math.floor(tx0), tx1 + 1e-9, 1.0):
        for tz in np.arange(math.floor(tz0), tz1 + 1e-9, 1.0):
            s = score(r, fm, (tx, tz), cave)
            if best is None or s > best[0] + 1e-12:
                best = (s, tx, tz)
    for _ in range(2):
        s0, bx, bz = best
        for dx in np.arange(-1.0, 1.0 + 1e-9, 0.25):
            for dz in np.arange(-1.0, 1.0 + 1e-9, 0.25):
                s = score(r, fm, (bx + dx, bz + dz), cave)
                if s > best[0] + 1e-12:
                    best = (s, bx + dx, bz + dz)
    return best


def model_doors(m):
    """The model's doors in model-relative cells (root (0, 0)): world_fit.doors on the model's parts."""
    import world_fit
    return world_fit.doors(world_fit.parts(m, (0.0, 0.0, SCALE), decode_vertices))


def door_root(doors, fm, maps, root):
    """SF-2: the root that brings the paired doors onto FireRed's entries: (root, paired count, spread of the moves)."""
    import world_fit
    entries = world_fit.entries(fm, maps)
    if not doors or not entries:
        return root, 0, 0.0
    paired = 0
    spread = 0.0
    for _ in range(2):
        placed = [dict(d, centre=(d['centre'][0] + root[0], d['centre'][1] + root[1]),
                       bbox=(d['bbox'][0] + root[0], d['bbox'][1] + root[0], d['bbox'][2] + root[1], d['bbox'][3] + root[1]))
                  for d in doors]
        moves = world_fit.door_pairs(placed, entries, PAIR)
        if not moves:
            return root, 0, 0.0
        mx = float(np.median([mv[0] for mv in moves]))
        mz = float(np.median([mv[1] for mv in moves]))
        spread = float(max(math.hypot(mv[0] - mx, mv[1] - mz) for mv in moves))
        paired = len(moves)
        root = (root[0] + mx, root[1] + mz)
    return root, paired, spread


def chain(maps, root, frm, to):
    """The root of map `to` in the frame `root` of map `frm`, from FireRed's connection between them
    (import_letsgo_field.same_frame)."""
    tx, tz = root
    a, b = maps[frm], maps[to]
    for c in a['connections']:
        if c['map'] != to:
            continue
        ox, oz = {'up': (c['offset'], -len(b['tiles'])), 'down': (c['offset'], len(a['tiles'])),
                  'left': (-len(b['tiles'][0]), c['offset']), 'right': (len(a['tiles'][0]), c['offset'])}[c['direction']]
        return (tx - ox, tz - oz)
    return None


def bands(fm, models):
    """SF-3: each model's band of its map, (x0, x1, z0, z1) in cells, end exclusive, and the seams."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    if len(models) == 1:
        return [[0, w, 0, h]]
    along_x = w > h
    n = w if along_x else h
    strips = [(a, min(a + STRIP, n)) for a in range(0, n, STRIP)]
    sc = []
    for mdl in models:
        row = []
        for a, b in strips:
            reg = (a, b, 0, h) if along_x else (0, w, a, b)
            row.append(score(mdl['_raster'], fm, mdl['root'], mdl['_cave'], reg))
        sc.append(row)
    owner = [max(range(len(models)), key=lambda k: sc[k][s]) for s in range(len(strips))]
    out = []
    for k in range(len(models)):
        mine = [s for s in range(len(strips)) if owner[s] == k]
        if not mine:
            out.append(None)
            continue
        lo, hi = min(mine), max(mine)
        while lo > 0 and sc[k][lo - 1] >= BAND_REACH and owner[lo - 1] != k:
            lo -= 1
            break
        while hi < len(strips) - 1 and sc[k][hi + 1] >= BAND_REACH and owner[hi + 1] != k:
            hi += 1
            break
        a, b = strips[lo][0], strips[hi][1]
        out.append([a, b, 0, h] if along_x else [0, w, a, b])
    for mdl, row in zip(models, sc):
        mdl['strip_scores'] = [round(v, 3) for v in row]
    return out


def register(romfs, rows, log=print):
    """rows: [{map, area, model}] in the design's order. Returns the rows with root, band, how, score, doors."""
    maps = world()
    models = []
    for row in rows:
        fm = maps[row['map']]
        m = load_model(romfs, row['area'], row['model'])
        cave = is_cave(fm, m)
        r = raster(m, cave)
        s, tx, tz = search(r, fm, cave)
        doors = model_doors(m)
        droot, paired, spread = door_root(doors, fm, maps, (tx, tz))
        models.append(dict(row, _raster=r, _cave=cave, _doors=doors, reg=(tx, tz), reg_score=s, door_root=droot,
                           paired=paired, spread=spread))
        log(f"{row['map']} {row['model']}: registered at ({tx:.2f}, {tz:.2f}) score {s:.3f}; {len(doors)} door(s), "
            f"{paired} paired, door root ({droot[0]:.2f}, {droot[1]:.2f})")
    for mdl in models:
        mdl['root'], mdl['how'] = (mdl['door_root'], 'doors') if mdl['paired'] else (mdl['reg'], 'registration')
    for area in dict.fromkeys(mdl['area'] for mdl in models):
        frame = [mdl for mdl in models if mdl['area'] == area]
        anchor = max(frame, key=lambda mdl: (mdl['paired'], -frame.index(mdl)))
        placed = {anchor['map']: anchor}
        queue = [anchor['map']]
        while queue:
            frm = queue.pop(0)
            for c in maps[frm]['connections']:
                to = next((mdl for mdl in frame if mdl['map'] == c['map'] and mdl['map'] not in placed), None)
                if to is None:
                    continue
                to['root'] = chain(maps, placed[frm]['root'], frm, to['map'])
                to['how'] = 'chain from ' + frm
                placed[to['map']] = to
                queue.append(to['map'])
    out = []
    for mid in dict.fromkeys(mdl['map'] for mdl in models):
        mine = [mdl for mdl in models if mdl['map'] == mid]
        for mdl, band in zip(mine, bands(maps[mid], mine)):
            mdl['band'] = band
    for mdl in models:
        cave = mdl['_cave']
        o = dict(map=mdl['map'], area=mdl['area'], model=mdl['model'],
                 root=[round(mdl['root'][0], 2), round(mdl['root'][1], 2)], how=mdl['how'], band=mdl['band'],
                 cave=cave, score=round(score(mdl['_raster'], maps[mdl['map']], mdl['root'], cave), 3),
                 registration=[round(mdl['reg'][0], 2), round(mdl['reg'][1], 2)], doors_paired=mdl['paired'])
        if 'strip_scores' in mdl:
            o['strip_scores'] = mdl['strip_scores']
        out.append(o)
        log(f"{o['map']} {o['model']}: root {o['root']} by {o['how']}, band {o['band']}, score {o['score']}")
    return out


def compare(want, have):
    """The rows whose root differs from the table's by more than a quarter cell (or that are missing)."""
    bad = []
    got = {(r['map'], r['model']): r for r in have}
    for r in want:
        h = got.get((r['map'], r['model']))
        if h is None or math.hypot(h['root'][0] - r['root'][0], h['root'][1] - r['root'][1]) > TOLERANCE \
                or h['band'] != r['band']:
            bad.append((r['map'], r['model'], r['root'], h and h['root']))
    return bad


def main(argv):
    if len(argv) < 2:
        print(__doc__.splitlines()[2])
        return 2
    t = json.load(open(TABLE, encoding='utf-8'))
    rows = [dict(map=r['map'], area=r['area'], model=r['model']) for r in t['models']]
    have = register(argv[1], rows)
    if '--check' in argv:
        bad = compare(t['models'], have)
        for b in bad:
            print('DIFFERS', *b)
        print('ok' if not bad else 'FAIL', len(have) - len(bad), 'of', len(have), 'roots as in the table')
        return 1 if bad else 0
    t['models'] = have
    json.dump(t, open(TABLE, 'w', encoding='utf-8'), indent=1)
    print('wrote', TABLE)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
