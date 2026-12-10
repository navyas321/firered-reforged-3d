"""The water rule of every map (row pallet-pond-walk-on-water-two-waters; the lead's ruling: FireRed's cells decide where one walks, the look follows).

One step, run on every map after its import, frozen or not (it reads the written files and writes a file of its own, `<map>_wet.glb`):

W1  A walkable FireRed cell whose Let's Go ground lies under Let's Go water (any sample's top surface is water, with a
    ground of Let's Go's under it: a bed below the water's level; where Let's Go draws water and no ground at all the game's own ground fills
    the cell, a hole of the height map, and is not this rule's) gets
    ground of its own place: its samples are set to the level of the cells with Let's Go ground round it (the lowest of them, resolved outward one ring at a time), and a
    quad at that height in the material of the nearest dry cell's ground is written. Bridges need no case of their own: a deck is a land
    surface of the files, so the cell's top is the deck, never the water under it.
W2  A FireRed water cell whose Let's Go ground is dry (Let's Go's water is not the top surface of every sample: any dry sample) shows water: it joins the
    map's ponds (`ponds` of the height file, the flat sheet the game draws on FireRed's water cells, S-17), at the level of its own ground
    (the ground there is Let's Go's drawn mesh, which a frozen map cannot cut away, so the sheet lies on it by `LIFT`), unless a pond holds it
    already or the map's height file names a sea level (`water`: the game draws that sea itself). One kind of water per cell: where Let's Go draws water (the cells of W1's test) the sheet is not laid.

Standard library and the importer's own readers (harbour_rules.classes / write_walk)."""
import math

LIFT = 0.004      # the lift harbour_rules.write_walk puts a ground quad above the height it samples

import area_rules
import harbour_rules


def _top(layers, j, i):
    items = layers.get((j, i))
    return max(items) if items else None


def _cell_samples(x, z, res):
    return [(z * res + dj, x * res + di) for dj in range(res) for di in range(res)]


def plan(fm, files, grid, res):
    """-> dict(raised=[((x, z), level, material)], dry={(x, z)}, rates): see the module text. A walkable cell under
    water with no dry walkable cell to take its level from stops with its name."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    layers, rates = harbour_rules.classes(files, w, h, res)

    def any_sunk(x, z):
        """A sample whose top surface is water with a ground of Let's Go's under it (a bed below the water's level)."""
        return any((_top(layers, j, i) or (0, '', ''))[1] == 'water' and any(c == 'land' for _, c, _ in layers[(j, i)]) for j, i in _cell_samples(x, z, res))

    def all_water(x, z):
        """Let's Go's water is the top surface of every sample of the cell."""
        return all((_top(layers, j, i) or (0, '', ''))[1] == 'water' for j, i in _cell_samples(x, z, res))

    walkable = {(x, z) for z in range(h) for x in range(w) if area_rules.walkable(fm, x, z) and fm['tiles'][z][x] != 'L'}
    wet = {c for c in walkable if any_sunk(*c)}
    # W1: outward from the dry walkable cells: a wet cell takes the lowest level of the cells with ground round it and the ground material of the first of them.
    level, material = {}, {}
    for (x, z) in sorted({(x, z) for z in range(h) for x in range(w)} - wet):
        samples = [grid[j][i] for j, i in _cell_samples(x, z, res)]
        level[(x, z)] = sum(samples) / len(samples)
        lands = [t[2] for t in (_top(layers, j, i) for j, i in _cell_samples(x, z, res)) if t is not None and t[1] == 'land']
        if lands:
            material[(x, z)] = max(sorted(set(lands)), key=lands.count)
    raised, todo = [], set(wet)
    while todo:
        ring = []
        for (x, z) in sorted(todo):
            near = [(x + a, z + b) for a in (-1, 0, 1) for b in (-1, 0, 1) if (a or b) and (x + a, z + b) in level and (x + a, z + b) in material]
            if near:
                ring.append(((x, z), min(level[c] for c in near), material[sorted(near, key=lambda c: (math.hypot(c[0] - x, c[1] - z), c))[0]]))
        if not ring:
            raise ValueError("%s: the walkable cells %s are under water and no cell with a ground of its own of Let's Go's is next to them: nothing to take their level and ground from" % (fm.get('id', '?'), sorted(todo)[:4]))
        for c, lv, mat in ring:
            level[c], material[c] = lv, mat
            raised.append((c, round(lv, 3), mat))
            todo.discard(c)
    missing = sorted({m for _, _, m in raised if m not in rates})
    if missing:
        raise ValueError("%s: the ground material(s) %s of the raised cells have no picture rate in the files" % (fm.get('id', '?'), missing))
    # W2: the FireRed water cells whose Let's Go ground is dry.
    dry = {(x, z) for z in range(h) for x in range(w) if fm['tiles'][z][x] == 'W' and not all_water(x, z)}
    return dict(raised=raised, dry=dry, rates=rates)


def apply(out, mid, fm, log=print):
    """The step on one map of `out`: the raised cells' samples set in its height file, the water cells Let's Go leaves dry added to its ponds, and
    `<map>_wet.glb` written and named in scenery.json. A map whose entry already names the file is left (the step ran). True when it wrote."""
    import hashlib
    import json
    import os
    mpath = os.path.join(out, 'scenery.json')
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest[mid]
    name = '%s_wet.glb' % mid
    if any(os.path.basename(e['path']) == name for e in entry['scenes']):
        return False
    hpath = os.path.join(out, mid + '_height.json')
    heights = json.load(open(hpath, encoding='utf-8'))
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry['scenes']]
    res = heights['res']
    got = plan(dict(fm, id=mid), files, heights['grid'], res)
    held = {tuple(c) for q in heights.get('ponds', []) for c in q['cells']}
    # A harbour's height file names the sea level (`water`): the game draws that sea itself on every water cell the ground leaves bare, so no sheet.
    fresh = set() if heights.get('water') is not None else got['dry'] - held
    added = area_rules.ponds(dict(fm, id=mid), lambda x, z: 0.0, fresh) if fresh else []
    for q in added:
        top = max(heights['grid'][j][i] for x, z in q['set'] for j, i in _cell_samples(x, z, res))
        heights.setdefault('ponds', []).append(dict(level=round(top + LIFT, 3), cells=[list(c) for c in sorted(q['set'])]))
    if not got['raised'] and not added:
        log('%s: no walkable cell under water, no water cell with dry ground (wet rules)' % mid)
        return False
    for (x, z), lv, _ in got['raised']:
        for j, i in _cell_samples(x, z, res):
            heights['grid'][j][i] = lv
    quads = [(c, m) for c, _, m in got['raised']]
    dst = os.path.join(out, name)
    info = harbour_rules.write_walk(dst, quads, got['rates'], files, heights['grid'], res)
    if info:
        entry['scenes'].append(dict(path='letsgo/%s' % name,
                                source="the wet rules (W1): ground on the walkable cells Let's Go's water covers",
                                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
    with open(hpath + '.part', 'w', encoding='utf-8') as f:
        json.dump(heights, f)
    os.replace(hpath + '.part', hpath)
    with open(mpath + '.part', 'w', encoding='utf-8') as f:
        json.dump(manifest, f, indent=1)
    os.replace(mpath + '.part', mpath)
    log('%s: wet rules: %d walkable cell(s) raised, %d water cell(s) given a pond' % (mid, len(got['raised']), sum(len(q['set']) for q in added)))
    return True
