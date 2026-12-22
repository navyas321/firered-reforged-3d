"""saffron-from-the-routes: FireRed holds Saffron twice, the town itself and the piece of it seen from Routes 5, 6, 7 and 8 (saffron_connection: the same
cells, cut out of the town's). That second map has no way in, so no house is placed on it and its house blocks took rock mounds. It takes the town's own
placed houses instead: each house file of the town, moved to where the same cells stand here. One maker (the town's import), two places it is drawn.

`apply(out, manifest, maps)` runs after every map of a run has been made. It may be run again: it first takes away what it put there before."""
import hashlib
import json
import os

import scene_ground
import terrain

# the map that is a piece of a town -> the town
PIECE_OF = {'saffron_connection': 'saffron'}
MARK = 'same_town'      # on a scene entry this step wrote: the town it was copied from
FILLED = ('rock', 'tree')      # what a house's cell took for want of the house; a fence or a sign stays


def offset(piece, town):
    """(dx, dz) such that every cell (x, z) of `piece` is the town's cell (x + dx, z + dz), or None when the piece is not a cut of the town."""
    def grid(fm):
        w = len(fm['tiles'][0])
        return [fm['cells'][z * w:(z + 1) * w] for z in range(len(fm['tiles']))]
    a, b = grid(town), grid(piece)
    w, h = len(b[0]), len(b)
    for dz in range(len(a) - h + 1):
        for dx in range(len(a[0]) - w + 1):
            if all(a[z + dz][dx:dx + w] == b[z] for z in range(h)):
                return dx, dz
    return None


def box(j):
    """(x0, z0, x1, z1) of everything a scene draws, in cells (its nodes are moved and scaled, never turned)."""
    lo, hi = [float('inf')] * 2, [float('-inf')] * 2

    def walk(i, at, k):
        node = j['nodes'][i]
        t, s = node.get('translation', [0.0, 0.0, 0.0]), node.get('scale', [1.0, 1.0, 1.0])
        at = [at[n] + k[n] * t[n] for n in range(3)]
        k = [k[n] * s[n] for n in range(3)]
        if 'mesh' in node:
            for prim in j['meshes'][node['mesh']]['primitives']:
                acc = j['accessors'][prim['attributes']['POSITION']]
                for n, axis in enumerate((0, 2)):
                    ends = (at[axis] + k[axis] * acc['min'][axis], at[axis] + k[axis] * acc['max'][axis])
                    lo[n], hi[n] = min(lo[n], *ends), max(hi[n], *ends)
        for c in node.get('children', []):
            walk(c, at, k)
    for root in j['scenes'][0]['nodes']:
        walk(root, [0.0] * 3, [1.0] * 3)
    return (lo[0], lo[1], hi[0], hi[1])


def lift_of(footprint, here, there, dx, dz):
    """How much higher the ground stands here than in the town under a house (the two maps are not held at one height): the middle of the differences at
    the footprint's cells."""
    x0, z0, x1, z1 = footprint
    w, h = len(here['grid'][0]) // here['res'], len(here['grid']) // here['res']
    got = sorted(terrain.sample(here['res'], here['grid'], x, z) - terrain.sample(there['res'], there['grid'], x + dx, z + dz)
                 for z in range(max(0, round(z0)), min(h, round(z1) + 1)) for x in range(max(0, round(x0)), min(w, round(x1) + 1)))
    return got[len(got) // 2] if got else 0.0


def drop_fills(path, cells):
    """Takes the placed things of a merged fill scene off `cells` (a `fill` node's translation is its cell). Returns how many."""
    j, blob = scene_ground._read(path)
    keep = []
    for i in j['scenes'][0]['nodes']:
        node = j['nodes'][i]
        t = node.get('translation', [0.0, 0.0, 0.0])
        if node.get('name') == 'fill' and (round(t[0]), round(t[2])) in cells:
            continue
        keep.append(i)
    gone = len(j['scenes'][0]['nodes']) - len(keep)
    if gone:
        j['scenes'][0]['nodes'] = keep
        scene_ground._write(path, j, blob)
    return gone


def _sha(path):
    with open(path, 'rb') as f:
        return hashlib.sha256(f.read()).hexdigest()


def apply(out, manifest, maps, log=print):
    """Puts each town's houses into its piece's scenery entry (in `manifest`, which the caller writes). Returns the maps it changed."""
    changed = []
    for mid, town in PIECE_OF.items():
        entry, source = manifest.get(mid), manifest.get(town)
        if not entry or not source or mid not in maps or town not in maps:
            continue
        at = offset(maps[mid], maps[town])
        hpaths = [os.path.join(out, m + '_height.json') for m in (mid, town)]
        if at is None or not all(os.path.exists(p) for p in hpaths):
            log(f'{mid}: {town}\'s houses are not put here: {"its cells are not a piece of the town" if at is None else "a height file is missing"}')
            continue
        dx, dz = at
        here, there = (json.load(open(p, encoding='utf-8')) for p in hpaths)
        for e in [e for e in entry['scenes'] if e.get(MARK)]:      # a run again: the earlier copies go first
            old = os.path.join(out, os.path.basename(e['path']))
            if os.path.exists(old):
                os.remove(old)
        entry['scenes'] = [e for e in entry['scenes'] if not e.get(MARK)]
        w, h = len(maps[mid]['tiles'][0]), len(maps[mid]['tiles'])
        covered, houses = set(), 0
        for n, e in enumerate(e for e in source['scenes'] if e.get('building') or e.get('doors')):
            src = os.path.join(out, os.path.basename(e['path']))
            if not os.path.exists(src):
                continue
            j, blob = scene_ground._read(src)
            x0, z0, x1, z1 = box(j)
            footprint = (x0 - dx, z0 - dz, x1 - dx, z1 - dz)
            if footprint[2] < -0.5 or footprint[3] < -0.5 or footprint[0] > w - 0.5 or footprint[1] > h - 0.5:
                continue      # a house the piece does not reach
            # the doorways' file spans the town: its parts are moved by the middle difference of the whole piece
            up = lift_of(footprint, here, there, dx, dz)
            if e.get('doors'):      # one node a doorway: only those that stand on the piece
                j['scenes'][0]['nodes'] = [r for r in j['scenes'][0]['nodes'] if -0.5 <= j['nodes'][r].get('translation', [0, 0, 0])[0] - dx <= w - 0.5
                                           and -0.5 <= j['nodes'][r].get('translation', [0, 0, 0])[2] - dz <= h - 0.5]
                if not j['scenes'][0]['nodes']:
                    continue
            for root in j['scenes'][0]['nodes']:
                t = j['nodes'][root].get('translation', [0.0, 0.0, 0.0])
                j['nodes'][root]['translation'] = [t[0] - dx, t[1] + up, t[2] - dz]
            dst = os.path.join(out, f'{mid}_town_{n}.glb')
            scene_ground._write(dst, j, blob)
            made = {k: v for k, v in e.items() if k != 'doors'}      # the piece has no doors that open: the doorways are drawn, not opened
            made.update(path=f'letsgo/{os.path.basename(dst)}', sha256=_sha(dst), **{MARK: town})
            entry['scenes'].append(made)
            if e.get('building'):
                houses += 1
                covered |= {(x, z) for z, row in enumerate(maps[mid]['tiles']) for x, c in enumerate(row)
                            if c == 'X' and footprint[0] <= x <= footprint[2] and footprint[1] <= z <= footprint[3]}
        gone = {tuple(f['cell']) for f in here.get('fill', []) if f['kind'] in FILLED and tuple(f['cell']) in covered}
        if gone:
            here['fill'] = [f for f in here['fill'] if tuple(f['cell']) not in gone]
        for x, z in covered:
            here['cover'][z][x] = 1.0
        with open(hpaths[0], 'w', encoding='utf-8') as fh:
            json.dump(here, fh)
        for e in entry['scenes']:
            if e.get('fills'):
                p = os.path.join(out, os.path.basename(e['path']))
                if os.path.exists(p) and drop_fills(p, gone) and 'sha256' in e:
                    e['sha256'] = _sha(p)
        log(f'{mid}: {houses} house(s) of {town} drawn here ({dx} cells west and {dz} north of where the town has them); {len(gone)} cell(s) lose their mound or tree')
        changed.append(mid)
    return changed
