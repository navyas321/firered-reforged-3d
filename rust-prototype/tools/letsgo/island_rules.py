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


MAX_SPREAD = 2.0       # an island whose walk samples span more than this is no tilt to level: it is a slope or a stair, left as it is
LEDGE_SPREAD = 1.0     # the same for an island that holds a ledge cell ('L'): a ledge is a real drop


def declined(tiles, isl, samples):
    """Why the median must not flatten this island, or None. A plain median flattens whatever the island holds: a ledge or a stair is a real drop (the walk
    letters are only . g p L, so a spread over the limits is the sign), and the tilt this rule is for (Route 23's 1.68) is under MAX_SPREAD."""
    spread = max(samples) - min(samples)
    if spread > LEDGE_SPREAD and any(tiles[z][x] == 'L' for x, z in isl):
        return 'it holds a ledge and its samples span %.2f (limit %.1f)' % (spread, LEDGE_SPREAD)
    if spread > MAX_SPREAD:
        return 'its samples span %.2f (limit %.1f)' % (spread, MAX_SPREAD)
    return None


def decide(fm, files, grid, res):
    """What rule I does with each island of `fm` on the files as they stand: `(flat, left)`. `flat`: [(island, level, ground material)] for those it sets on
    one level; `left`: [(island, reason)] for those it leaves (no ground material drawn over it, a bridge's deck over it, or `declined`). One decision for
    the importer's two readers: the wet rules' bank step (which leaves a face to rule I only on a `flat` island) and `apply`."""
    import area_rules
    import harbour_rules
    import scenery_kinds
    import wet_rules
    import world_fit
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    _, rates = harbour_rules.classes(files, w, h, res)
    found = islands(fm)
    if not found:
        return [], []
    owner = {c: k for k, isl in enumerate(found) for c in isl}
    count = [dict() for _ in found]
    bridge = set()
    for f in files:
        for _, mat, t in world_fit.glb_triangles(f, materials=True):
            own = (mat or '').split('|')[0]
            k = owner.get(area_rules.cell_of(sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3))
            if k is None:
                continue
            if scenery_kinds.is_bridge(own):
                bridge.add(k)
            elif mat in rates and scenery_kinds.is_ground(own) and scenery_kinds.standing_piece(own) is None:
                count[k][mat] = count[k].get(mat, 0) + 1
    flat, left = [], []
    for k, isl in enumerate(found):
        samples = [grid[j][i] for c in isl for j, i in wet_rules._cell_samples(c[0], c[1], res)]
        if k in bridge:
            left.append((isl, 'a bridge lies over it: a bridge is no island'))
        elif not count[k]:
            left.append((isl, 'no ground material in the files'))
        elif declined(fm['tiles'], isl, samples):
            left.append((isl, declined(fm['tiles'], isl, samples)))
        else:
            flat.append((isl, round(island_level(samples), 3), max(sorted(count[k]), key=count[k].get)))
    return flat, left


def covered(fm, entry, files=None, grid=None, res=1):
    """The cells rule I owns on a map: the cells of every island it sets on one level, where the map stands on Let's Go's ground (apply's own gate), else
    none. The wet rules' bank step (W8) leaves their edges to rule I: W8 runs first and would lay a face at the old, tilted edge, and rule I lays the island's
    own faces at its one level, so an island would carry two sets. With `files` and `grid` (the importer's) only the islands `decide` sets flat count: an
    island rule I leaves keeps W8's faces, or nobody lays any. Without them every island counts (the pure helpers' tests)."""
    if entry.get('ground') == 'firered' or entry.get('cave'):
        return set()
    if files is not None and grid is not None:
        flat, _ = decide(fm, files, grid, res)
        return set().union(*[isl for isl, _, _ in flat]) if flat else set()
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


def _clear_hole(rows, j, i):
    """Sample (j, i) of the height file's `holes` (rows of '0'/'1' letters, or of booleans) is no longer one the game fills."""
    r = rows[j]
    rows[j] = r[:i] + '0' + r[i + 1:] if isinstance(r, str) else r[:i] + [False] + r[i + 1:]


def apply(out, mid, fm, log=print):
    """The step on one map of `out` (after the wet rules, which have laid W8's faces at the old tilted edge, except on the islands this step sets flat:
    `covered`): for each island of `fm` that `decide` sets flat the ground the files draw on its cells is cut away (wet_rules.cut_ground at the cell edges),
    one flat piece at the island's level takes its place (`<map>_island.glb`, harbour_rules.write_walk's flat quads in the ground material under it),
    the walk height of its samples is that level and the game's own fill (`holes`) is off there (the piece is the ground: a fill at the same height
    would be a second sheet on it), and its bank faces stand from the level down under the water (`<map>_islandbank.glb`). An island it leaves (no ground
    material, a bridge, over the spread limits) is logged with the reason and gets W8's own faces here, at the edge the files draw, if the wet rules left
    it none. A map whose entry already names `<map>_island.glb` is left (the step ran). True when it changed anything."""
    import hashlib
    import json
    import os
    import area_rules
    import harbour_rules
    import wet_rules
    mpath = os.path.join(out, 'scenery.json')
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest[mid]
    name, bank_name = '%s_island.glb' % mid, '%s_islandbank.glb' % mid
    found = [] if entry.get('ground') == 'firered' or entry.get('cave') else islands(fm)      # only on Let's Go's ground
    if not found or any(os.path.basename(e['path']) in (name, bank_name) for e in entry['scenes']):
        return False
    hpath = os.path.join(out, mid + '_height.json')
    heights = json.load(open(hpath, encoding='utf-8'))
    res = heights['res']
    grid = heights['grid']
    files = [os.path.join(out, os.path.basename(e['path'])) for e in entry['scenes']]
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    flat, left = decide(fm, files, grid, res)
    for isl, why in left:
        log('%s: island rule I: the island at %s is left as it is: %s' % (mid, sorted(isl)[0], why))
    # the level of each island and the material it is drawn in
    level_of = {c: lv for isl, lv, _ in flat for c in isl}
    quads = [(c, mat) for isl, _, mat in flat for c in isl]
    left_cells = set().union(*[isl for isl, _ in left]) if left else set()
    # the ground on the island's cells goes (every level: nothing is above -1e9), cut at the cells' edges
    cut = 0
    dst = os.path.join(out, name)
    info = None
    if quads:
        for e, f in zip(entry['scenes'], files):
            n = wet_rules.cut_ground(f, {c: -1e9 for c in level_of})
            if n:
                e['sha256'] = hashlib.sha256(open(f, 'rb').read()).hexdigest()
                cut += n
        info = harbour_rules.write_walk(dst, quads, harbour_rules.classes(files, w, h, res)[1], files, grid, res, flat=level_of)
        entry['scenes'].append(dict(path='letsgo/%s' % name, source="rule I: an island ringed by water stands on one level",
                                    sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
        hole_rows = heights.get('holes')
        for c, lv in level_of.items():
            for j, i in wet_rules._cell_samples(c[0], c[1], res):
                grid[j][i] = lv
                if hole_rows:
                    _clear_hole(hole_rows, j, i)
        json.dump(heights, open(hpath, 'w', encoding='utf-8'))
    # its bank faces: from the level down under the water, on the island's edges alone (a left island's too: W8's, at the edge the files draw)
    levels = {}
    for f in files:
        for t in wet_rules._body_triangles(f):
            for v in t:
                c = area_rules.cell_of(v[0], v[2])
                if 0 <= c[1] < h and 0 <= c[0] < w and fm['tiles'][c[1]][c[0]] == 'W':
                    levels[c] = min(levels.get(c, v[1]), v[1])
    faces, material = [], None
    if levels:
        material = wet_rules.bank_material(files, max(levels.values()))
    if material:
        if quads:
            faces += island_faces(fm['tiles'], set(level_of), levels, wet_rules.GroundAt([dst]).at)
        if left_cells:
            faces += island_faces(fm['tiles'], left_cells, levels, wet_rules.GroundAt(files).at)
    if faces:
        bdst = os.path.join(out, bank_name)
        binfo = wet_rules.write_bank(bdst, faces, *material)
        entry['scenes'].append(dict(path='letsgo/%s' % bank_name, source="rule I: the island's bank faces, from its level down under the water",
                                    sha256=hashlib.sha256(open(bdst, 'rb').read()).hexdigest(), **binfo))
    if not quads and not faces:
        return False
    with open(mpath + '.part', 'w', encoding='utf-8') as fh:
        json.dump(manifest, fh, indent=1)
    os.replace(mpath + '.part', mpath)
    log('%s: rule I: %d island(s) set on one level, %d ground triangle(s) cut, %d bank face(s)' % (mid, len(flat), cut, len(faces)))
    return True
