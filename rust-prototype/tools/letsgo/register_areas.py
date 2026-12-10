"""SF-2: where each Let's Go area model lies on FireRed's grid (its root), found by rule and kept as data.

usage: python register_areas.py <Let's Go RomFS root> [--check]
(With rows in the table's `pending` list, a plain run places only those, beside the rows already there, and moves them to `models`.)
Reads the models named in letsgo_roots.json (which model draws which FireRed map), finds each one's root and band, and
writes the table back (with --check it only compares with the table, within a quarter cell, and exits 1 on a
difference). Nothing of the Let's Go files is written: the table holds names and numbers measured from them.

The rule, at 100 Let's Go units to a FireRed cell:
1. Registration (SF-2a): every model is laid on its map where the scenery that does not move (trees, cliffs and rock
   standing on the ground; in a cave the walls and where there is no floor) best covers FireRed's blocking cells and
   least covers the cells one walks on, and its water best lies on FireRed's water: score = share of blocking cells
   covered - share of walkable cells covered (+ share of water cells under water - share of walkable cells under
   water, on a map with water). A cell is covered when half its 4 x 4 samples are. Buildings do not vote: each is
   moved onto its own entry anyway (WR-10). Sharpness = the best score less the mean of the scores one cell round it.
2. Frames: the models of one Let's Go area folder share a frame. A frame holding a released area keeps that area's
   released root (the table's `released`) as its anchor; the tool's own answer for it is printed beside it as a check.
   Otherwise the anchor is the model whose registration is sharpest. Every other model of the frame whose map is
   joined to an already placed one by FireRed's connections gets its root by that chain (as Route 1 from Pallet
   Town), then settles on its own best registration within SETTLE cells of that start (SF-2b); a model the chain
   does not reach keeps its own registration. A released root never moves.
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
import game_data, gfpak, gfbmdl, scenery_kinds  # noqa: E402
from gf2glb import decode_vertices  # noqa: E402

TABLE = os.path.join(HERE, 'letsgo_roots.json')
SCALE = 0.01          # Let's Go units to a FireRed cell
Q = 25.0              # raster step in model units: 4 x 4 samples per cell (world_fit.SUB)
HIGH = 25.0           # standing: more than a quarter cell above the ground (world_fit.HIGH)
STRIP = 10
BAND_REACH = 0.2
TOLERANCE = 0.25      # a quarter cell


def lane_maps():
    """R17: the maps whose model is fitted to FireRed's lane (import_letsgo_field MAPS `lane`): no chain is taken from them."""
    import import_letsgo_field
    return {m for m, v in import_letsgo_field.MAPS.items() if v.get('lane')}


SETTLE = 3.0          # SF-2b: a chained model settles on its own best registration within 3 cells


def world_path():
    """FireRed's world.json: the game's one data set (FR3D_GAME_DATA), else this tree's data folder."""
    return game_data.data_file('world.json', os.path.join(HERE, '..', '..'))


def world():
    return {m['id']: m for m in json.load(open(world_path(), encoding='utf-8'))['maps']}


def load_model(romfs, area, name):
    """The area model (the largest entry of its pack, as import_letsgo_field.py reads it)."""
    files = gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', area, name + '.gfpak'))
    return gfbmdl.load(max(files, key=lambda f: len(f[1]))[1])


def materials(m):
    return sorted({m['materials'][p['material']]['name'] or '' for g in m['groups'] for p in m['meshes'][g['mesh']]['polys']})


def is_cave(fm):
    """SF-10: a cave is a map FireRed's own header calls underground (MAP_TYPE_UNDERGROUND, pokefirered include/constants/map_types.h:8; for
    example data/maps/SeafoamIslands_1F/map.json:9 `"map_type": "MAP_TYPE_UNDERGROUND"`). Seafoam's floors showed why it is not read
    from the model: their shadow tables (`shadowtable02_t`) are of the tree kind's names, so a "no tree" test called them open ground."""
    return fm['map_type'] == 'MAP_TYPE_UNDERGROUND'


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

    # SF-2a: the place is measured on what does not move: the ground one walks on (ground, paving), and standing on it
    # trees and rock (cliffs; in a cave the walls and where there is no floor), and the water. Buildings, doors, signs,
    # fences and props do not vote: each building is moved onto its own entry anyway (WR-10).
    ground = np.full((H, W), -1e9)
    for name, _, tp in tris:
        if scenery_kinds.kind(name, cave) in ('ground', 'paving'):
            c = cells(tp)
            if c is not None:
                np.maximum.at(ground, (c[0], c[1]), c[2])
    valid = ground > -1e8
    g = _fill(ground, valid)
    layers = {k: np.zeros((H, W), dtype=bool) for k in ('block', 'water', 'walk')}
    for name, _, tp in tris:
        k = scenery_kinds.kind(name, cave)
        if k == 'water' or k == 'walk':
            c = cells(tp)
            if c is not None:
                layers[k][c[0], c[1]] = True
            continue
        if k not in ('tree', 'rock'):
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
    sh = shares(r, root[0], root[1], w, h, ['block', 'floor', 'water'])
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
    s = float((blk & X).sum() / nX - (blk & walk).sum() / nW)
    Wt = c == 'W'
    if region is not None:
        Wt = Wt & m
    if Wt.any():
        # The water's edge: FireRed's water cells under the model's water, less the cells one walks on under it.
        wet = sh['water'] >= 0.5
        s += float((wet & Wt).sum() / Wt.sum() - (wet & walk).sum() / nW)
    return s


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
    # A cave model's own grid: its vertices lie on multiples of 100 units, one cell, and FireRed's cell edges lie at k - 0.5, so a cave's root
    # is a whole cell plus a half on both axes (Mt. Moon 1F (-0.5, -0.5), Rock Tunnel (-5.5, -5.5)): no finer step is the model's own.
    lo_x, lo_z = (math.floor(tx0) + 0.5, math.floor(tz0) + 0.5) if cave else (math.floor(tx0), math.floor(tz0))
    for tx in np.arange(lo_x, tx1 + 1e-9, 1.0):
        for tz in np.arange(lo_z, tz1 + 1e-9, 1.0):
            s = score(r, fm, (tx, tz), cave)
            if best is None or s > best[0] + 1e-12:
                best = (s, tx, tz)
    for _ in range(0 if cave else 2):
        s0, bx, bz = best
        for dx in np.arange(-1.0, 1.0 + 1e-9, 0.25):
            for dz in np.arange(-1.0, 1.0 + 1e-9, 0.25):
                s = score(r, fm, (bx + dx, bz + dz), cave)
                if s > best[0] + 1e-12:
                    best = (s, bx + dx, bz + dz)
    return best


def carry(mdl, placed, maps):
    """CE-8: a model that already has a root on a connected map of its frame (town004_00 draws Cerulean and Route 24) is the SAME
    model in the same place: its root here is that root moved by FireRed's own offset between the two maps, never a second
    settle (two roots for one model would tear the seam between the maps). True when it took one."""
    prior = next((p for p in placed.values() if p['model'] == mdl['model'] and p['map'] != mdl['map']), None)
    if prior is None:
        return False
    start = chain(maps, prior['root'], prior['map'], mdl['map'])
    if start is None:
        return False
    mdl['chain'] = start
    mdl['root'] = start
    mdl['how'] = 'chain from ' + prior['map'] + ', same model carried'
    return True


def settle(r, fm, start, cave, reach=SETTLE):
    """SF-2b: the best registration within `reach` cells of a chained starting place: at 1 cell, then at a quarter
    cell round the best, never further than `reach` from the start."""
    sx, sz = start
    best = (score(r, fm, start, cave), sx, sz)
    steps = np.arange(-reach, reach + 1e-9, 1.0)
    for dx in steps:
        for dz in steps:
            s = score(r, fm, (sx + dx, sz + dz), cave)
            if s > best[0] + 1e-12:
                best = (s, sx + dx, sz + dz)
    for _ in range(0 if cave else 2):  # a cave's root stays on the model's own cell grid (see search)
        _, bx, bz = best
        for dx in np.arange(-1.0, 1.0 + 1e-9, 0.25):
            for dz in np.arange(-1.0, 1.0 + 1e-9, 0.25):
                x, z = bx + dx, bz + dz
                if abs(x - sx) <= reach + 1e-9 and abs(z - sz) <= reach + 1e-9:
                    s = score(r, fm, (x, z), cave)
                    if s > best[0] + 1e-12:
                        best = (s, x, z)
    return (float(best[1]), float(best[2]))


def sharpness(r, fm, root, cave):
    """How much the score at a root stands above the mean of the scores one cell round it."""
    s = score(r, fm, root, cave)
    ring = [score(r, fm, (root[0] + dx, root[1] + dz), cave) for dx in (-1, 0, 1) for dz in (-1, 0, 1) if dx or dz]
    return s - sum(ring) / len(ring)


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


def register(romfs, rows, log=print, released=None, fixed=None):
    """rows: [{map, area, model}] in the design's order; released: {model: [tx, tz]} the released roots (SF-2a).
    Returns the rows with root, band, how, score, registration, sharpness (and, for a released model, the tool's own
    answer and how far it lands from the released root).

    fixed: rows of the table already placed (with root, band and the rest). Given, `rows` are NEW rows added to a table that
    shipped: a fixed row never moves, is not registered again and is not returned; a frame holding one is anchored on it, and the
    new rows of that frame chain from it by FireRed's connections (a new row no chain reaches settles on its own best registration,
    the sharpest of them anchoring the rest of its group the same way). No map may have both fixed and new rows."""
    maps = world()
    released = released or {}
    fixed = fixed or []
    assert not {r['map'] for r in fixed} & {r['map'] for r in rows}, 'a map has both fixed and new rows'
    models = []
    for row in rows:
        fm = maps[row['map']]
        m = load_model(romfs, row['area'], row['model'])
        cave = is_cave(fm)
        r = raster(m, cave)
        s, tx, tz = search(r, fm, cave)
        sharp = sharpness(r, fm, (tx, tz), cave)
        models.append(dict(row, _raster=r, _cave=cave, reg=(tx, tz), reg_score=s, sharp=sharp,
                           root=(tx, tz), how='registration'))
        log(f"{row['map']} {row['model']}: registered at ({tx:.2f}, {tz:.2f}) score {s:.3f} sharpness {sharp:.3f}")
    pinned = [dict(row, _fixed=True, reg=tuple(row['registration']), root=tuple(row['root'])) for row in fixed]
    for area in dict.fromkeys(mdl['area'] for mdl in models):
        frame = [mdl for mdl in models if mdl['area'] == area]
        held = [p for p in pinned if p['area'] == area]
        placed = {}
        queue = []

        def expand():
            while queue:
                frm = queue.pop(0)
                for c in ([] if frm in lane_maps() else maps[frm]['connections']):
                    to = next((mdl for mdl in frame if mdl['map'] == c['map'] and mdl['map'] not in placed), None)
                    if to is None:
                        continue
                    start = chain(maps, placed[frm]['root'], frm, to['map'])
                    # CE-8: every model of the frame that draws this map stands on ONE root (one Let's Go frame: a bridge drawn by two of them
                    # must meet). A model that already has a root on a connected map (town004_00 draws Cerulean and Route 24) fixes it: that
                    # root moved by FireRed's own offset, never a second settle; else the first model settles and the others take its root.
                    group = [to] + [other for other in frame if other['map'] == to['map'] and other is not to]
                    fixed_one = next((g for g in group if g['model'] in released), None)
                    if fixed_one is not None:
                        root, how = tuple(float(v) for v in released[fixed_one['model']]), 'released'
                    elif any(carry(g, placed, maps) for g in group):
                        # A model carried from another map keeps that root (the seam between the two maps). A model of the map that is NOT carried
                        # (Route 24's own road024_00: Let's Go lays it 1.5 cells from where FireRed's offset puts it, 0.34 against 0.57) settles on
                        # its own registration within SETTLE of the chain, as any chained model does: forced onto the carried root it culled
                        # its trees and hedges off the wrong cells and left the field bare.
                        fixed_one = next(g for g in group if g.get('how', '').endswith('carried'))
                        root, how = fixed_one['root'], fixed_one['how']
                        for g in group:
                            if g is not fixed_one and not g.get('how', '').endswith('carried'):
                                g['chain'] = start
                                g['root'] = settle(g['_raster'], maps[g['map']], start, g['_cave'])
                                g['how'] = 'chain from ' + frm + ', settled'
                        for g in group:
                            if g.get('how', '').endswith('carried'):
                                g['chain'] = start
                        placed[to['map']] = to
                        queue.append(to['map'])
                        continue
                    else:
                        to['root'] = settle(to['_raster'], maps[to['map']], start, to['_cave'])
                        root, how = to['root'], 'chain from ' + frm + ', settled'
                    for g in group:
                        g['chain'] = start
                        g['root'], g['how'] = root, (how if g is to or how == 'released' else how.replace(', settled', ', shared with ' + to['model']))
                    placed[to['map']] = to
                    queue.append(to['map'])

        if held:
            # A frame of a shipped table: its placed rows stay where they are and the new rows chain from them.
            for p in held:
                placed.setdefault(p['map'], p)
            queue.extend(placed)
            expand()
            while True:
                loose = [mdl for mdl in frame if mdl['map'] not in placed]
                if not loose:
                    break
                anchor = max(loose, key=lambda mdl: (round(mdl['sharp'], 6), -frame.index(mdl)))
                placed[anchor['map']] = anchor
                queue.append(anchor['map'])
                expand()
            continue
        kept = [mdl for mdl in frame if mdl['model'] in released]
        if kept:
            anchor = kept[0]
            anchor['root'] = tuple(float(v) for v in released[anchor['model']])
            anchor['how'] = 'released'
            d = math.hypot(anchor['reg'][0] - anchor['root'][0], anchor['reg'][1] - anchor['root'][1])
            log(f"{anchor['map']} {anchor['model']}: released root {anchor['root']} kept; the tool's own answer "
                f"({anchor['reg'][0]:.2f}, {anchor['reg'][1]:.2f}) lands {d:.2f} cells from it")
        else:
            anchor = max(frame, key=lambda mdl: (round(mdl['sharp'], 6), -frame.index(mdl)))
        placed[anchor['map']] = anchor
        queue.append(anchor['map'])
        expand()
    # D-890/D-892: a cave floor of `rows` stands where Let's Go's own placement and FireRed's warps put it (cave_arrival.py), never where a score
    # found it. The walk runs over every cave floor of the table (the shipped ones too, only to place their neighbours); only the new floors take
    # their root from it (a shipped row never moves).
    if any(mdl['_cave'] for mdl in models):
        import cave_arrival
        cave_rows = [dict(map=p['map'], model=p['model']) for p in pinned if p.get('cave')] + [dict(map=mdl['map'], model=mdl['model']) for mdl in models if mdl['_cave']]
        other = [dict(map=p['map'], model=p['model']) for p in pinned if not p.get('cave')] + [dict(map=mdl['map'], model=mdl['model']) for mdl in models if not mdl['_cave']]
        arrival = cave_arrival.arrival_roots(cave_arrival.zone_warps(romfs), maps, cave_rows, other, log=log)      # a floor it cannot place stops the import, named
        for mdl in models:
            if mdl['_cave']:
                tx, tz, how = arrival[mdl['map']]
                mdl['root'], mdl['how'] = (tx, tz), how
                log(f"{mdl['map']} {mdl['model']}: root ({tx}, {tz}) by {how}")
    # CE-8: the models of one area folder share one frame, so a map drawn by several of them that no chain reached stands them all on ONE root:
    # the sharpest registration's (each one's own registration is a noisy estimate of the same root; route 12's three models differed by 8 cells).
    for mid in dict.fromkeys(mdl['map'] for mdl in models):
        for area in dict.fromkeys(mdl['area'] for mdl in models if mdl['map'] == mid):
            lone = [mdl for mdl in models if mdl['map'] == mid and mdl['area'] == area and mdl['how'] == 'registration']
            if len(lone) > 1 and len(lone) == len([mdl for mdl in models if mdl['map'] == mid and mdl['area'] == area]):
                top = max(lone, key=lambda mdl: (round(mdl['sharp'], 6), -lone.index(mdl)))
                for mdl in lone:
                    if mdl is not top:
                        mdl['root'], mdl['how'] = top['root'], 'registration, shared with ' + top['model']
    for mid in dict.fromkeys(mdl['map'] for mdl in models):
        mine = [mdl for mdl in models if mdl['map'] == mid]
        for mdl, band in zip(mine, bands(maps[mid], mine)):
            mdl['band'] = band
    out = []
    for mdl in models:
        cave = mdl['_cave']
        o = dict(map=mdl['map'], area=mdl['area'], model=mdl['model'],
                 root=[round(mdl['root'][0], 2), round(mdl['root'][1], 2)], how=mdl['how'], band=mdl['band'],
                 cave=cave, score=round(score(mdl['_raster'], maps[mdl['map']], mdl['root'], cave), 3),
                 registration=[round(mdl['reg'][0], 2), round(mdl['reg'][1], 2)], sharpness=round(mdl['sharp'], 3))
        if 'chain' in mdl:
            o['chain_start'] = [round(mdl['chain'][0], 2), round(mdl['chain'][1], 2)]
        if mdl['how'] == 'released':
            o['released_check'] = round(math.hypot(mdl['reg'][0] - mdl['root'][0], mdl['reg'][1] - mdl['root'][1]), 2)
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


def write_table(t, path=None):
    """Writes the table whole or not at all: beside it first (<table>.new), then one os.replace. A failure at any point (a value that is
    not JSON, a full disk) leaves the table as it was and no half-written file behind; the table is never edited in place."""
    path = path or TABLE
    new = path + ".new"
    try:
        with open(new, "w", encoding="utf-8") as f:
            json.dump(t, f, indent=1)
        os.replace(new, path)
    except BaseException:
        if os.path.exists(new):
            os.remove(new)
        raise


def main(argv):
    if len(argv) < 2:
        print(__doc__.splitlines()[2])
        return 2
    t = json.load(open(TABLE, encoding='utf-8'))
    rows = [dict(map=r['map'], area=r['area'], model=r['model']) for r in t['models']]
    if '--check' in argv:
        # The rows of the shipped table only: `pending` rows have no root yet, and a root is never moved by rows added after it.
        have = register(argv[1], rows, released=t.get('released'))
        bad = compare(t['models'], have)
        for b in bad:
            print('DIFFERS', *b)
        print('ok' if not bad else 'FAIL', len(have) - len(bad), 'of', len(have), 'roots as in the table')
        return 1 if bad else 0
    pending = t.get('pending') or []
    if pending:
        # Rows added to the table after it shipped: placed beside the shipped rows, which stay where they are (their files are a
        # release's). Each becomes a row of `models` (in this order); `pending` is then empty.
        new = register(argv[1], [dict(map=r['map'], area=r['area'], model=r['model']) for r in pending], released=t.get('released'), fixed=t['models'])
        t['models'] = t['models'] + new
        t['pending'] = []
    else:
        t['models'] = register(argv[1], rows, released=t.get('released'))
    write_table(t)
    print('wrote', TABLE)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
