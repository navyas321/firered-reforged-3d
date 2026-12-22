"""one-sea (BUG-18d92d0a): the game lays the sea as one sheet over FireRed's sea cells and past the sea borders, so a sea map's made files draw no
open sea of their own: the donor's sea sheets, frames and wave cards go, the shore's foam strips (`<map>_foam.glb`, rule W6) stay. `<map>_water.glb`
keeps one triangle of no area in the sea's material: the game takes the water's look from that file, and draws nothing of it.

WHICH water is the sea is decided here and nowhere else (review of #1699): the height file's `sea` is {level, open, cells}: the cells of the map the game's
sheet lies on, at `level` in the map's files; `open`: past the map's edges lies the sea. The game reads it and decides nothing; a map without the key has its
files' own water and no sheet."""
import collections
import hashlib
import json
import os
import struct

import glb_stage
import harbour_rules
import low_over_walked
import scenery_kinds
import terrain
import wet_rules

SEA = -0.5          # tiles: the sea's level in a map's files
NEAR = 0.2          # a sheet or wave card this near it is the sea's; water higher or lower is inland


def block_is_water(maps, fm, block):
    """presentation's world_fill::block_is_water: every cell of `fm` showing the metatile is water; a block `fm` shows nowhere is judged by the other maps
    of its primary tileset."""
    def judge(m):
        wet = dry = False
        for c, ch in zip(m.get('cells') or (), ''.join(m['tiles'])):
            if c & 0x3ff == block:
                if ch == 'W':
                    wet = True
                else:
                    dry = True
        return wet and not dry if wet or dry else None
    got = judge(fm)
    if got is not None:
        return got
    primary = (fm.get('tilesets') or [None])[0]
    others = [judge(m) for m in maps.values() if (m.get('tilesets') or [None])[0] == primary and block < 0x280]
    others = [v for v in others if v is not None]
    return bool(others) and all(others)


def is_sea_map(maps, fm, entry):
    """A map the game's sea lies round: its border is water (all four blocks), or its manifest names sea edges."""
    border = fm.get('border') or []
    return bool(entry.get('sea_edges')) or (len(border) == 4 and all(block_is_water(maps, fm, b & 0x3ff) for b in border))


def _round_cell(c):
    return ((c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1))


def joined_water(maps, fm):
    """The water cells of `fm` in a four-neighbour group that goes on, across a border, into the water of a connected sea map (Pallet's into Route 21)."""
    water = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'}
    w, d = len(fm['tiles'][0]), len(fm['tiles'])
    todo = []
    for c in fm.get('connections') or []:
        nb = maps.get(c['map'])
        if not nb or not nb.get('tiles') or not is_sea_map(maps, nb, {}):
            continue
        nw, nd = len(nb['tiles'][0]), len(nb['tiles'])
        wet = lambda x, z: 0 <= x < nw and 0 <= z < nd and nb['tiles'][z][x] == 'W'      # noqa: E731
        if c['direction'] in ('up', 'down'):
            z, nz = (0, nd - 1) if c['direction'] == 'up' else (d - 1, 0)
            todo += [(x, z) for x in range(w) if (x, z) in water and wet(x - c['offset'], nz)]
        elif c['direction'] in ('left', 'right'):
            x, nx = (0, nw - 1) if c['direction'] == 'left' else (w - 1, 0)
            todo += [(x, z) for z in range(d) if (x, z) in water and wet(nx, z - c['offset'])]
    out = set()
    while todo:
        cell = todo.pop()
        if cell not in out:
            out.add(cell)
            todo += [n for n in _round_cell(cell) if n in water]
    return out


def sea_of(maps, fm, entry, heights, files):
    """The map's sea, from FireRed's tiles, the water its files draw (before any of it goes) and its heights: None where it has none, else
    (the key's dict, the water cells that are NOT the sea, whose own water stays)."""
    w, d = len(fm['tiles'][0]), len(fm['tiles'])
    water = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'}
    open_ = is_sea_map(maps, fm, entry)
    ponds = {tuple(c) for p in heights.get('ponds') or [] for c in p['cells']}
    tops = wet_rules.water_tops(files, dict(tiles=['W' * w] * d))
    at_sea = lambda c: abs(tops[c] - SEA) <= NEAR      # noqa: E731
    before = {tuple(c) for c in (heights.get('sea') or {}).get('cells', [])}       # files already stripped draw no sea
    if open_:
        sea = {c for c in water - ponds if c not in tops or at_sea(c)}
    else:
        sea = {c for c in joined_water(maps, fm) - ponds if (c in tops and at_sea(c)) or c in before}
    border = fm.get('border') or []
    if not sea and not (open_ and len(border) == 4 and all(block_is_water(maps, fm, b & 0x3ff) for b in border)):
        return None
    cells = set(sea)
    grid, res = heights.get('grid'), heights.get('res')
    if grid and res:
        low = lambda c: terrain.sample(res, grid, c[0], c[1]) <= SEA + 0.02      # noqa: E731
        inside = lambda c: 0 <= c[0] < w and 0 <= c[1] < d and c not in water    # noqa: E731
        # water under a roof or a deck: no water cell of FireRed's, but the files draw the sea on it and no ground stands over it
        todo = list(sea)
        while todo:
            for n in _round_cell(todo.pop()):
                if inside(n) and n not in cells and low(n) and (n in before or (n in tops and at_sea(n))):
                    cells.add(n)
                    todo.append(n)
        # the sheet goes on under the land beside it, so the shore's own ground and bank hide its squares; never over ground that lies lower
        cells |= {n for c in list(cells) for n in _round_cell(c) if inside(n) and not low(n)}
    return dict(level=SEA, open=open_, cells=[list(c) for c in sorted(cells)]), water - cells


def _sea_water(material):
    return scenery_kinds.kind(material) == 'water' and not scenery_kinds.is_sea_rock(material)


def drop_file(path, carrier=False, stays=frozenset()):
    """Takes the sea's water triangles out of one glb (`carrier`: one of them stays with no area, for the look; `stays`: the cells whose water is not
    the sea); how many went."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    uses = collections.Counter(nd['mesh'] for nd in j['nodes'] if 'mesh' in nd)
    gone, kept = 0, False
    for i, m in list(low_over_walked._nodes(j)):
        nd = j['nodes'][i]
        prims, touched = [], False
        for p in j['meshes'][nd['mesh']]['primitives']:
            mat = j['materials'][p['material']].get('name', '').split('|')[0] if 'material' in p else ''
            if 'indices' not in p or not _sea_water(mat):
                prims.append(p)
                continue
            pos = harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])
            idx = [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
            keep, out = [], 0
            for t in range(0, len(idx) - 2, 3):
                ks = idx[t:t + 3]
                at = [[r[0] * pos[k][0] + r[1] * pos[k][1] + r[2] * pos[k][2] + r[3] for r in (m[0], m[1], m[2])] for k in ks]
                middle = (round(sum(p_[0] for p_ in at) / 3), round(sum(p_[2] for p_ in at) / 3))
                if all(abs(p_[1] - SEA) <= NEAR for p_ in at) and middle not in stays:
                    out += 1
                else:
                    keep += ks
            if not out:
                prims.append(p)
                continue
            gone += out
            touched = True
            if not keep and carrier and not kept:
                keep, kept = [idx[0]] * 3, True
            if keep:
                prims.append(dict(p, indices=wet_rules._append(j, b, start, [(k,) for k in keep], None, indices=True)))
        if not touched:
            continue
        mesh = dict(j['meshes'][nd['mesh']], primitives=prims)
        if not prims:
            uses[nd['mesh']] -= 1
            del nd['mesh']
        elif uses[nd['mesh']] > 1:
            uses[nd['mesh']] -= 1
            j['meshes'].append(mesh)
            nd['mesh'] = len(j['meshes']) - 1
        else:
            j['meshes'][nd['mesh']] = mesh
    if gone:
        b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
        j['buffers'][0]['byteLength'] = len(b) - start
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(binary)) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return gone


def apply(out, entry, fm, maps, log=print, mid=''):
    """The step over one map's written scene files; `entry` is its scenery.json entry (hashes set). Writes the height file's `sea` and takes that sea's
    water out of the files. Returns how many triangles went."""
    if not is_sea_map(maps, fm, entry) and not joined_water(maps, fm):
        return 0      # no sea reaches the map: nothing of it is read
    hpath = os.path.join(out, os.path.basename(entry['heights'])) if entry.get('heights') else None
    heights = {}
    if hpath and os.path.exists(hpath):
        with open(hpath, encoding='utf-8') as fh:
            heights = json.load(fh)
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry.get('scenes', [])]
    files = [f for f in files if f.endswith('.glb') and not f.endswith('_foam.glb') and os.path.exists(f)]
    got = sea_of(maps, fm, entry, heights, files)
    if heights and heights.get('sea') != (got and got[0]):
        if got:
            heights['sea'] = got[0]
        else:
            heights.pop('sea', None)
        with open(hpath + '.part', 'w', encoding='utf-8') as fh:
            json.dump(heights, fh)
        os.replace(hpath + '.part', hpath)
    if not got:
        return 0
    total = 0
    for e in entry.get('scenes', []):
        f = os.path.join(out, os.path.basename(e['path']))
        if f not in files:
            continue
        n = drop_file(f, carrier=f.endswith('_water.glb'), stays=got[1])
        if n:
            total += n
            with open(f, 'rb') as fh:
                e['sha256'] = hashlib.sha256(fh.read()).hexdigest()
    if total:
        log('%s: one sea: %d sea triangle(s) left to the game\'s one sheet' % (mid, total))
    return total
