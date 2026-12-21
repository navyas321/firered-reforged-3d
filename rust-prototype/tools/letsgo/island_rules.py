"""Rule I (route23-river-slab): an island of walked cells ringed by water stands on ONE level and has a bank face down to the bed on every side. Pure
helpers (no model, no map object): the importer feeds them FireRed's tiles (`fm['tiles']`, rows of letters: W water, X blocked, anything else walked) and the
walk-ground samples of the island. Order in the importer: after rule P (the water level it reads) and rule D (the outline)."""
import statistics


def islands(fm):
    """The islands of `fm`: each a set of (x, z) cells, a four-neighbour group of walked cells (neither 'W' nor 'X') whose every neighbour is water. A group
    that has a blocked neighbour (a rock, a wall), a neighbour past the map's edge, or that is joined to the shore (the shore is walked cells that reach an
    edge or a blocked cell) is no island. From FireRed's tiles alone."""
    tiles = fm['tiles']
    h, w = len(tiles), len(tiles[0])
    seen, out = set(), []
    for z in range(h):
        for x in range(w):
            if tiles[z][x] in 'WX' or (x, z) in seen:
                continue
            group, todo, ring = {(x, z)}, [(x, z)], True
            seen.add((x, z))
            while todo:
                a, b = todo.pop()
                for n in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)):
                    if not (0 <= n[0] < w and 0 <= n[1] < h):
                        ring = False
                        continue
                    c = tiles[n[1]][n[0]]
                    if c == 'W':
                        continue
                    if c == 'X':
                        ring = False
                        continue
                    if n not in seen:
                        seen.add(n)
                        group.add(n)
                        todo.append(n)
            if ring:
                out.append(group)
    return out


def covered(fm, entry):
    """The cells rule I owns on a map: every island's cells where the map stands on Let's Go's ground (apply's own gate), else none. The wet rules' bank
    step (W8) leaves their edges to rule I: W8 runs first and would lay a face at the old, tilted edge, and rule I lays the island's own faces at its
    one level, so an island would carry two sets."""
    if entry.get('ground') == 'firered' or entry.get('cave'):
        return set()
    return set().union(*islands(fm)) if islands(fm) else set()


def without_island_edges(faces, cells):
    """W8's faces `[(a, b, top_a, top_b, bottom, (dx, dz))]` (the face looks toward the water, so the land cell is half a tile past the middle of its line,
    on the (dx, dz) side) with those standing on a land cell of `cells` taken out."""
    cells = set(cells)
    if not cells:
        return faces
    return [f for f in faces if (int((f[0][0] + f[1][0]) / 2 + f[5][0] * 0.5 + 0.5 + 1e6) - 1000000,
                                 int((f[0][1] + f[1][1]) / 2 + f[5][1] * 0.5 + 0.5 + 1e6) - 1000000) not in cells]


def island_level(samples):
    """The one level of an island: the median of its walk-ground samples (the two sides of Route 23's island disagree by 0.9: neither side is the level)."""
    return statistics.median(samples)


def island_faces(tiles, cells, levels, ground):
    """The bank faces of an island (W8's own faces, wet_rules.bank_faces, on the island's edges alone): `tiles` with every walked cell that is not one of
    `cells` read as water, so the only land edges are the island's. `levels`: {water cell: level}; `ground(x, z)`: the heights of the ground drawn there."""
    import wet_rules
    mask = [''.join('W' if (x, z) not in cells and c != 'W' else c for x, c in enumerate(row)) for z, row in enumerate(tiles)]
    return wet_rules.bank_faces(mask, levels, ground)


def apply(out, mid, fm, log=print):
    """The step on one map of `out` (after the wet rules, which have laid W8's faces at the old tilted edge): for each island of `fm` (`islands`) the ground the
    files draw on its cells is cut away (wet_rules.cut_ground at the cell edges), one flat piece at the island's level takes its place
    (`<map>_island.glb`, harbour_rules.write_walk's flat quads in the ground material under it), the walk height of its samples is that level (the map's
    height file), and its bank faces stand from the level down under the water (`<map>_islandbank.glb`). A map whose entry already names
    `<map>_island.glb` is left (the step ran). True when it changed anything."""
    import hashlib
    import json
    import os
    import area_rules
    import harbour_rules
    import scenery_kinds
    import terrain
    import world_fit
    import wet_rules
    mpath = os.path.join(out, 'scenery.json')
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest[mid]
    name, bank_name = '%s_island.glb' % mid, '%s_islandbank.glb' % mid
    found = [] if entry.get('ground') == 'firered' or entry.get('cave') else islands(fm)      # only on Let's Go's ground
    if not found or any(os.path.basename(e['path']) == name for e in entry['scenes']):
        return False
    hpath = os.path.join(out, mid + '_height.json')
    heights = json.load(open(hpath, encoding='utf-8'))
    res = heights['res']
    grid = heights['grid']
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry['scenes']]
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    _, rates = harbour_rules.classes(files, w, h, res)
    cells = set().union(*found)
    # the level of each island: the median of the walk samples under its cells; the material: the ground the files draw most over it
    level_of, quads = {}, []
    for isl in found:
        samples = [grid[j][i] for c in isl for j, i in wet_rules._cell_samples(c[0], c[1], res)]
        lv = round(island_level(samples), 3)
        count = {}
        for f in files:
            for _, mat, t in world_fit.glb_triangles(f, materials=True):
                own = (mat or '').split('|')[0]
                mx, mz = sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3
                if area_rules.cell_of(mx, mz) in isl and mat in rates and scenery_kinds.is_ground(own) and scenery_kinds.standing_piece(own) is None:
                    count[mat] = count.get(mat, 0) + 1
        if not count:
            log('%s: island rule I: the island at %s has no ground material in the files: left as it is' % (mid, sorted(isl)[0]))
            continue
        mat = max(sorted(count), key=count.get)
        for c in isl:
            level_of[c] = lv
            quads.append((c, mat))
    if not quads:
        return False
    # the ground on the island's cells goes (every level: nothing is above -1e9), cut at the cells' edges
    cut = 0
    for e, f in zip(entry['scenes'], files):
        n = wet_rules.cut_ground(f, {c: -1e9 for c in level_of})
        if n:
            e['sha256'] = hashlib.sha256(open(f, 'rb').read()).hexdigest()
            cut += n
    dst = os.path.join(out, name)
    info = harbour_rules.write_walk(dst, quads, rates, files, grid, res, flat=level_of)
    entry['scenes'].append(dict(path='letsgo/%s' % name, source="rule I: an island ringed by water stands on one level",
                                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
    for c, lv in level_of.items():
        for j, i in wet_rules._cell_samples(c[0], c[1], res):
            grid[j][i] = lv
    json.dump(heights, open(hpath, 'w', encoding='utf-8'))
    # its bank faces: from the level down under the water, on the island's edges alone
    levels = {}
    for f in files:
        for t in wet_rules._body_triangles(f):
            for v in t:
                c = area_rules.cell_of(v[0], v[2])
                if 0 <= c[1] < h and 0 <= c[0] < w and fm['tiles'][c[1]][c[0]] == 'W':
                    levels[c] = min(levels.get(c, v[1]), v[1])
    faces = []
    if levels:
        material = wet_rules.bank_material(files, max(levels.values()))
        drawn = wet_rules.GroundAt([dst])
        faces = island_faces(fm['tiles'], cells, levels, drawn.at) if material else []
    if faces:
        bdst = os.path.join(out, bank_name)
        binfo = wet_rules.write_bank(bdst, faces, *material)
        entry['scenes'].append(dict(path='letsgo/%s' % bank_name, source="rule I: the island's bank faces, from its level down under the water",
                                    sha256=hashlib.sha256(open(bdst, 'rb').read()).hexdigest(), **binfo))
    with open(mpath + '.part', 'w', encoding='utf-8') as fh:
        json.dump(manifest, fh, indent=1)
    os.replace(mpath + '.part', mpath)
    log('%s: rule I: %d island(s) set on one level, %d ground triangle(s) cut, %d bank face(s)' % (mid, len(found), cut, len(faces)))
    return True
