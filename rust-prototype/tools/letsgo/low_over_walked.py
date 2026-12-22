"""BUG-2601b098, one rule for every kind: nothing that stands (a fence, a gate's or a house's wall, a prop, a tree) keeps a part under head height over a cell one walks
on. A last step over a map's written scene files, measured as the walk-through census measures (8 or more of a cell's 16 samples). The part over such a cell goes, cut at
the cell's edge; what stands over other cells and what is over head height stays. A fence's post is never cut in two: one in such a cell moves to the cell's edge,
beside the fence that goes on there, or goes when none does. An outdoor map's step; a cave's are not touched."""
import collections
import json
import math
import os
import struct

import area_rules
import glb_stage
import harbour_rules
import scenery_kinds
import terrain
import world_fit
import wet_rules

POST = 0.5      # tiles: a joined piece of a fence narrower than this both ways is a post
GAP = 0.02      # tiles: a moved post stands this far outside the cell it left
TINY = 1e-9
EDGE = 0.005     # tiles: the square cut is this much wider, so no edge of what stays lies on the cell's own line (the census counts a point on it)
NOT_SCENES = ('_water.glb', '_wet.glb', '_foam.glb', '_bed.glb', '_bank.glb', '_skirt.glb', '_walk.glb')
ONES = ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0))


def _at(tri, w):
    return tuple(sum(w[q] * tri[q][k] for q in range(3)) for k in range(3))


def _half(poly, tri, axis, bound, above):
    """The part of the polygon (barycentric weights of `tri`) on one side of the plane `axis` = `bound`."""
    out = []
    for i, a in enumerate(poly):
        b = poly[(i + 1) % len(poly)]
        da, db = _at(tri, a)[axis] - bound, _at(tri, b)[axis] - bound
        if not above:
            da, db = -da, -db
        if da >= 0:
            out.append(a)
        if (da > 0 > db) or (da < 0 < db):
            t = da / (da - db)
            out.append(tuple(a[q] + t * (b[q] - a[q]) for q in range(3)))
    return out


def _has_area(poly, tri):
    if len(poly) < 3:
        return False
    p = [_at(tri, w) for w in poly]
    total = [0.0, 0.0, 0.0]
    for i in range(1, len(p) - 1):
        u, v = [p[i][k] - p[0][k] for k in range(3)], [p[i + 1][k] - p[0][k] for k in range(3)]
        for k in range(3):
            total[k] += u[(k + 1) % 3] * v[(k + 2) % 3] - u[(k + 2) % 3] * v[(k + 1) % 3]
    return sum(c * c for c in total) > TINY * TINY


def take_cell(polys, tri, cell, top):
    """`polys` without what lies over `cell` under the height `top`: each split at the cell's four sides, and what is inside them at `top`."""
    cx, cz = cell
    return take_box(polys, tri, (cx - 0.5 - EDGE, cx + 0.5 + EDGE, cz - 0.5 - EDGE, cz + 0.5 + EDGE), top, True)


def take_box(polys, tri, box, level, above_stays):
    """`polys` without what lies inside `box` (x0, x1, z0, z1) on one side of the height `level`: under it where `above_stays`, else over it."""
    out = []
    x0, x1, z0, z1 = box
    for poly in polys:
        inside = poly
        for axis, bound, above in ((0, x0, True), (0, x1, False), (2, z0, True), (2, z1, False)):
            gone = _half(inside, tri, axis, bound, not above)
            if _has_area(gone, tri):
                out.append(gone)
            inside = _half(inside, tri, axis, bound, above)
            if not _has_area(inside, tri):
                inside = []
                break
        if inside:
            rest = _half(inside, tri, 1, level, above_stays)
            if _has_area(rest, tri):
                out.append(rest)
    return out


def _nodes(j):
    """(node index, world matrix) of every node with a mesh."""
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd:
            yield i, m
        stack += [(c, m) for c in nd.get('children', [])]


def _standing(j, b, start, p, m):
    """(positions in the world, indices, material name) of a primitive that stands; None of one that does not."""
    mat = j['materials'][p['material']].get('name', '') if 'material' in p else ''
    if 'indices' not in p or not (scenery_kinds.is_standing(mat, False) or scenery_kinds.is_sea_rock(mat)):
        return None
    pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, b, start, p['attributes']['POSITION'])]
    return pos, [k[0] for k in harbour_rules._accessor(j, b, start, p['indices'])], mat


def _cells_of(tri, ground):
    """{cell: the samples of it the triangle stands in}."""
    out = collections.defaultdict(set)
    g = ground(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3)
    for sx, sz in world_fit.low_samples(tri, g):
        out[(sx // world_fit.SUB, sz // world_fit.SUB)].add((sx, sz))
    return out


def named(files, fm, ground, doors):
    """The cells the walk-through census names over `files`: walked, no door's, half their samples or more under something that stands."""
    samples = collections.defaultdict(set)
    for path in files:
        j, b, start = harbour_rules._read(path)
        for i, m in _nodes(j):
            for p in j['meshes'][j['nodes'][i]['mesh']]['primitives']:
                got = _standing(j, b, start, p, m)
                if got is None:
                    continue
                pos, idx, _ = got
                for t in range(0, len(idx) - 2, 3):
                    for c, ss in _cells_of([pos[k] for k in idx[t:t + 3]], ground).items():
                        samples[c] |= ss
    return {c for c, ss in samples.items() if len(ss) * 2 >= world_fit.SUB ** 2 and c not in doors and area_rules.walkable(fm, *c)}


def _pieces(pos, idx):
    """The triangles (first index of each) grouped where they share a place."""
    parent = {}

    def find(k):
        while parent.setdefault(k, k) != k:
            parent[k] = parent[parent[k]]
            k = parent[k]
        return k
    key = [tuple(round(v, 3) for v in p) for p in pos]
    for t in range(0, len(idx) - 2, 3):
        a = find(key[idx[t]])
        for k in idx[t + 1:t + 3]:
            parent[find(key[k])] = a
    out = collections.defaultdict(list)
    for t in range(0, len(idx) - 2, 3):
        out[find(key[idx[t]])].append(t)
    return list(out.values())


def _posts(pos, idx, cells):
    """{triangle: (dx, dz) | None} for the triangles of each post: (0, 0) it stays whole, a move to the edge of the cell it stands in, None it goes."""
    groups = _pieces(pos, idx)
    boxes = []
    for g in groups:
        ps = [pos[idx[t + q]] for t in g for q in range(3)]
        boxes.append((min(p[0] for p in ps), max(p[0] for p in ps), min(p[2] for p in ps), max(p[2] for p in ps)))
    out = {}
    for g, (x0, x1, z0, z1) in zip(groups, boxes):
        if x1 - x0 >= POST or z1 - z0 >= POST:
            continue
        mx, mz = (x0 + x1) / 2, (z0 + z1) / 2
        cell = area_rules.cell_of(mx, mz)
        move = (0.0, 0.0)
        if cell in cells:
            cx, cz = cell
            ways = []
            for step, d in (((-1, 0), (cx - 0.5 - GAP - x1, 0.0)), ((1, 0), (cx + 0.5 + GAP - x0, 0.0)), ((0, -1), (0.0, cz - 0.5 - GAP - z1)), ((0, 1), (0.0, cz + 0.5 + GAP - z0))):
                if (cx + step[0], cz + step[1]) in cells:
                    continue
                nx, nz = mx + d[0], mz + d[1]
                # the fence goes on there: another of its pieces reaches into that cell
                nc = (cx + step[0], cz + step[1])
                if any(o is not g and b[0] < nc[0] + 0.5 and b[1] > nc[0] - 0.5 and b[2] < nc[1] + 0.5 and b[3] > nc[1] - 0.5 for o, b in zip(groups, boxes)):
                    ways.append((abs(d[0]) + abs(d[1]), d))
            move = min(ways)[1] if ways else None
        for t in g:
            out[t] = move
    return out


def _local(m, d, up=0.0):
    """The move `d` (world x and z; `up`: in height) in the node's own frame."""
    a = [[m[r][c] for c in range(3)] for r in range(3)]
    det = (a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0]) + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]))
    want = (d[0], up, d[1])
    out = []
    for c in range(3):
        swapped = [[want[r] if k == c else a[r][k] for k in range(3)] for r in range(3)]
        s = swapped
        out.append((s[0][0] * (s[1][1] * s[2][2] - s[1][2] * s[2][1]) - s[0][1] * (s[1][0] * s[2][2] - s[1][2] * s[2][0]) + s[0][2] * (s[1][0] * s[2][1] - s[1][1] * s[2][0])) / det)
    return tuple(out)


def _top(ground, cell):
    """The height a part over `cell` must stand above to stay: head height over the highest ground in or beside it (the census measures a piece against the ground
    under the piece's own middle, which on a slope is not the cell's)."""
    return max(ground(cell[0] + dx / 4, cell[1] + dz / 4) for dx in range(-4, 5) for dz in range(-4, 5)) + world_fit.WALK_TOP + EDGE


def _under(tri, cells):
    """The cells of `cells` the triangle's box reaches into."""
    x0, x1, z0, z1 = min(v[0] for v in tri), max(v[0] for v in tri), min(v[2] for v in tri), max(v[2] for v in tri)
    return sorted(c for c in cells if x0 < c[0] + 0.5 and x1 > c[0] - 0.5 and z0 < c[1] + 0.5 and z1 > c[1] - 0.5)


ROCK_OVER = 0.25      # square cells of a sea rock's box over an open cell: it stands there (FireRed's own two-cell rock only meets its neighbours)


def open_cells(fm, doors=()):
    """The cells he walks or surfs: neither blocked nor, on water, closed to surfing (FireRed's sea rocks stand on water cells with collision bits)."""
    w, cells = len(fm['tiles'][0]), fm.get('cells') or []
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)
            if c != 'X' and not (c == 'W' and (not cells or cells[z * w + x] & 0xc00)) and (x, z) not in doors}


def rock_cells(fm):
    """FireRed's own rocks in the water: water cells with collision bits."""
    w, cells = len(fm['tiles'][0]), fm.get('cells') or []
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row) if c == 'W' and cells and cells[z * w + x] & 0xc00}


def _rocks(pos, idx, cells, rocks=frozenset()):
    """{triangle: (0, 0) it stays whole, None it goes, or a drop for each corner} for a sea rock: each rock is one piece, and a rock over a cell he walks or surfs
    goes whole (BUG-d7776c1a: one sliced at a cell's edge left slabs and blades). One that also holds a cell where FireRed has a rock stays, and its corners over
    the walked and surfed cells go down to its own foot (nothing is cut, so nothing is left as a slab)."""
    out = {}
    for g in _pieces(pos, idx):
        ps = [pos[idx[t + q]] for t in g for q in range(3)]
        x0, x1, z0, z1 = min(p[0] for p in ps), max(p[0] for p in ps), min(p[2] for p in ps), max(p[2] for p in ps)
        over = any((min(x1, x + 0.5) - max(x0, x - 0.5)) * (min(z1, z + 0.5) - max(z0, z - 0.5)) >= ROCK_OVER
                   and min(x1, x + 0.5) > max(x0, x - 0.5) and min(z1, z + 0.5) > max(z0, z - 0.5)
                   for x in range(int(x0 - 0.5), int(x1 + 1.5)) for z in range(int(z0 - 0.5), int(z1 + 1.5)) if (x, z) in cells)
        # a piece that holds a cell where FireRed has a rock (its middle) stays: nothing of FireRed's goes bare
        held = over and any(x0 <= x <= x1 and z0 <= z <= z1 for x, z in rocks)
        foot = min(p[1] for p in ps)

        def drop(p):
            if any(abs(p[0] - x) <= 0.5 and abs(p[2] - z) <= 0.5 for x, z in rocks) or (math.floor(p[0] + 0.5), math.floor(p[2] + 0.5)) not in cells:
                return 0.0
            return foot - p[1]
        for t in g:
            fall = [drop(pos[idx[t + q]]) for q in range(3)] if held else []
            out[t] = fall if any(fall) else (0.0, 0.0) if held or not over else None
    return out


def cut_file(path, cells, ground, whole=False, boxes=None, pick=_standing, surfed=frozenset(), rocks=frozenset()):
    """The file with nothing standing under head height over `cells` (`whole`: at any height); the number of triangles cut, moved or taken.
    `boxes` ({(x0, x1, z0, z1): height}) with `pick` (which primitives, as `_standing` gives them): what of those lies over a box above its height goes.
    `surfed`, `rocks`: the cells he walks or surfs and FireRed's own rocks in the water (a sea rock over the former goes whole)."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    uses = collections.Counter(nd['mesh'] for nd in j['nodes'] if 'mesh' in nd)
    changed = 0
    for i, m in list(_nodes(j)):
        nd = j['nodes'][i]
        prims = [dict(p, attributes=dict(p['attributes'])) for p in j['meshes'][nd['mesh']]['primitives']]
        touched = False
        for p in prims:
            got = pick(j, b, start, p, m)
            if got is None:
                continue
            pos, idx, mat = got
            posts = _posts(pos, idx, cells) if scenery_kinds.kind(mat) == 'fence' else {}
            if surfed and scenery_kinds.is_sea_rock(mat):
                posts = _rocks(pos, idx, surfed, rocks)
            keep, made = [], []      # made: (corners, weights, move) of each new vertex

            def vertex(ks, ws, move=None):
                if move is None:
                    for q in range(3):
                        if ws[q] == 1.0:
                            return ks[q]
                made.append((ks, ws, move))
                return len(pos) + len(made) - 1
            cut = 0
            for t in range(0, len(idx) - 2, 3):
                ks = idx[t:t + 3]
                if t in posts:
                    d = posts[t]
                    if d == (0.0, 0.0):
                        keep += ks
                        continue
                    cut += 1
                    if isinstance(d, list):
                        keep += [vertex(ks, ONES[q], _local(m, (0.0, 0.0), d[q])) if d[q] else ks[q] for q in range(3)]
                    elif d is not None:
                        local = _local(m, d)
                        keep += [vertex(ks, ONES[q], local) for q in range(3)]
                    continue
                tri = [pos[k] for k in ks]
                if boxes is not None:
                    over = sorted(k for k in boxes if min(v[0] for v in tri) < k[1] and max(v[0] for v in tri) > k[0] and min(v[2] for v in tri) < k[3]
                                  and max(v[2] for v in tri) > k[2] and max(v[1] for v in tri) > boxes[k])
                else:
                    over = _under(tri, cells) if whole else sorted(c for c in _cells_of(tri, ground) if c in cells)
                if not over:
                    keep += ks
                    continue
                cut += 1
                polys = [list(ONES)]
                for c in over:
                    polys = take_box(polys, tri, c, boxes[c], False) if boxes is not None else take_cell(polys, tri, c, math.inf if whole else _top(ground, c))
                for poly in polys:
                    ids = [vertex(ks, w) for w in poly]
                    for k in range(1, len(ids) - 1):
                        keep += [ids[0], ids[k], ids[k + 1]]
            if not cut:
                continue
            changed += cut
            touched = True
            if made:
                for name, ai in sorted(p['attributes'].items()):
                    rows = wet_rules._rows(j, b, start, ai)
                    a = j['accessors'][ai]
                    floats = a['componentType'] == 5126 or a.get('normalized', False)
                    new = []
                    for ks, ws, move in made:
                        row = wet_rules._mix(rows, ks, ws, normal=name == 'NORMAL', floats=floats)
                        if move is not None and name == 'POSITION':
                            row = tuple(row[r] + move[r] for r in range(3))
                        new.append(row)
                    rows += new
                    if floats and a['componentType'] != 5126:
                        rows = [tuple(int(round(v)) for v in r) for r in rows]
                    p['attributes'][name] = wet_rules._append(j, b, start, rows, ai)
            p['indices'] = wet_rules._append(j, b, start, [(k,) for k in keep], None, indices=True)
        if touched:
            prims = [p for p in prims if 'indices' not in p or j['accessors'][p['indices']]['count']]
            mesh = dict(j['meshes'][nd['mesh']], primitives=prims)
            if uses[nd['mesh']] > 1:      # one thing drawn at several places: only this one is cut
                uses[nd['mesh']] -= 1
                j['meshes'].append(mesh)
                nd['mesh'] = len(j['meshes']) - 1
            elif prims:
                j['meshes'][nd['mesh']] = mesh
            if not prims:
                del nd['mesh']
    if changed:
        b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
        j['buffers'][0]['byteLength'] = len(b) - start
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(binary)) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return changed


def apply(out, mid, fm, entry, log=print, doors=(), maps=None):
    """The step over one map: `entry` is its scenery.json entry, whose hashes are set for the files cut. Returns whether a file changed."""
    hpath = os.path.join(out, mid + '_height.json')
    if fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' or not os.path.exists(hpath):
        return False
    with open(hpath, encoding='utf-8') as fh:
        heights = json.load(fh)
    ground = lambda x, z: terrain.sample(heights['res'], heights['grid'], x, z)
    scenes = [(e, os.path.join(out, os.path.basename(e['path']))) for e in entry['scenes'] if not e['path'].endswith(NOT_SCENES)]
    doors = set(doors)
    if maps is not None and fm.get('warps'):      # FireRed's ways in keep what stands on them (a door in its wall)
        doors |= {tuple(c) for e in world_fit.entries(fm, maps) for c in e['cells']}
    import loose_things      # (lazily: it reads this module's pieces)
    free = loose_things.free_cells(fm, doors)
    held = set()
    known = maps is not None and fm.get('cells') and fm.get('warps') is not None
    if known:
        import block_fit
        ours, ways = block_fit.building_metatiles(maps), world_fit.entries(fm, maps)
        held = {c for e in ways for c in block_fit.building_block(fm, e, ways, ours)}
    plants = loose_things.plant_cells(fm, held | doors) if known else set()
    dropped = 0
    for e, f in scenes:
        n = loose_things.drop_file(f, free, plants)
        if n:
            dropped += n
            with open(f, 'rb') as fh:
                e['sha256'] = wet_rules.hashlib.sha256(fh.read()).hexdigest()
    if dropped:
        log('%s: loose rocks and props where FireRed has nothing of their kind: %d triangle(s) not drawn' % (mid, dropped))
    vines = {f: loose_things.vine_pairs(f) for _, f in scenes}      # BUG-c14b1eaf: read while every wall still stands
    cells = named([f for _, f in scenes], fm, ground, doors)
    surfed = open_cells(fm, doors)
    rocks = rock_cells(fm)
    total = 0
    for e, f in scenes:
        n = cut_file(f, cells, ground, surfed=surfed, rocks=rocks)
        n += loose_things.vines_file(f, vines[f])      # a wall takes its vines with it
        if n:
            total += n
            with open(f, 'rb') as fh:
                e['sha256'] = wet_rules.hashlib.sha256(fh.read()).hexdigest()
    if total:
        log('%s: nothing under head height over a walked cell: %d triangle(s) cut, moved or taken over %d cell(s) %s (BUG-2601b098)' % (mid, total, len(cells), sorted(cells)[:12]))
    return bool(total or dropped)
