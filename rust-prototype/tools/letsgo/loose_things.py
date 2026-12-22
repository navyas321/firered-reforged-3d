"""One rule (batch 6 beside FireRed, L3 L5 L8 L9): a small thing of the model stands only where FireRed has a thing of its kind. A boulder, a board, a bench or a
lamp whose whole foot lies on ground one walks on, or along a post fence, is nothing of FireRed's: it is not drawn. The rocks were never cut outdoors (the
walk-through census counts no rock), and a thing covering less than half a walked cell was left."""
import collections
import json
import struct

import area_rules
import glb_stage
import harbour_rules
import low_over_walked
import scenery_kinds
import wet_rules
import world_fit

SMALL = 3.0      # tiles: a piece wider or deeper than this is a cliff or a wall, never a loose thing
LOW = 0.6      # tiles: a strip longer than SMALL is a loose line of rocks only this low; a taller one is a cliff
UP = 0.3         # tiles: a piece not this tall is paving or a patch
PROPS = ('lamp', 'roadbench')      # the props the model strews along a way (a potted plant or a board keeps its own rules)


def may_go(material):
    kind = scenery_kinds.kind(material)
    if any(k in material.lower() for k in ('stair', 'step', 'kaidan')):
        return False
    return kind == 'rock' or (kind == 'prop' and any(k in material.lower() for k in PROPS))


def free_cells(fm, doors=()):
    """The cells FireRed has no rock, board or lamp on: grass, paving and tall grass one walks on, and its fences' cells."""
    w, cells = len(fm['tiles'][0]), fm.get('cells') or []
    fences = set(fm.get('fence_metatiles') or ())
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)
            if (x, z) not in doors and (c in '.gp' or (c == 'X' and cells and cells[z * w + x] & 0x3ff in fences))}


def loose(pos, idx, free, whole=False):
    """The first indices of the triangles of every loose piece: small (or a low strip), standing up, and no cell under it but `free` ones. `whole`: pieces
    over one another in plan are one thing (a lamp's foot, pole and head)."""
    out = set()
    boxes = []
    for g in low_over_walked._pieces(pos, idx):
        ps = [pos[idx[t + q]] for t in g for q in range(3)]
        boxes.append(([min(p[a] for p in ps) for a in range(3)], [max(p[a] for p in ps) for a in range(3)], list(g)))
    if whole:
        joined = []
        for lo, hi, g in sorted(boxes, key=lambda b: b[0][0]):
            for k in [k for k in joined if all(lo[a] <= k[1][a] + 0.05 and k[0][a] <= hi[a] + 0.05 for a in (0, 2))]:
                joined.remove(k)
                lo, hi, g = [min(lo[a], k[0][a]) for a in range(3)], [max(hi[a], k[1][a]) for a in range(3)], g + k[2]
            joined.append((lo, hi, g))
        boxes = joined
    for (x0, y0, z0), (x1, y1, z1), g in boxes:
        wide, narrow, high = max(x1 - x0, z1 - z0), min(x1 - x0, z1 - z0), y1 - y0      # (its own height: the height map takes a rock's top for ground)
        if high < UP or narrow > SMALL or (wide > SMALL and high > LOW):
            continue
        under = {(x, z) for x in range(area_rules.cell_of(x0 + 0.05, z0)[0], area_rules.cell_of(x1 - 0.05, z0)[0] + 1)
                 for z in range(area_rules.cell_of(x0, z0 + 0.05)[1], area_rules.cell_of(x0, z1 - 0.05)[1] + 1)}
        if under and under <= free:
            out |= set(g)
    return out


def plant_cells(fm, held=()):
    """The cells FireRed draws a tree or a fence on, never a building: blocked, of that kind, in no house's prop and not in `held` (the buildings' blocks)."""
    houses = [p for p in fm.get('props', ()) if p.get('kind') in ('house', 'lab')]
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)
            if c == 'X' and (x, z) not in held and area_rules.fill_kind(fm, x, z) in ('tree', 'fence')
            and not any(p['at'][0] <= x < p['at'][0] + p['size'][0] and p['at'][1] <= z < p['at'][1] + p['size'][1] for p in houses)}


def _cells(lo, hi):
    return {(x, z) for x in range(area_rules.cell_of(lo[0] + 0.05, 0)[0], area_rules.cell_of(hi[0] - 0.05, 0)[0] + 1)
            for z in range(area_rules.cell_of(0, lo[2] + 0.05)[1], area_rules.cell_of(0, hi[2] - 0.05)[1] + 1)}


def strays(pieces, allowed):
    """The pieces of building that stand on FireRed's trees alone (saffron-ochre-wall-slab). `pieces`: [(lo, hi)] boxes of the file's building pieces;
    pieces whose boxes touch are one building, and it goes only when every cell under all of it is in `allowed`. Returns their indices."""
    group = list(range(len(pieces)))

    def root(i):
        while group[i] != i:
            group[i] = group[group[i]]
            i = group[i]
        return i
    order = sorted(range(len(pieces)), key=lambda i: pieces[i][0][0])
    for n, i in enumerate(order):
        for k in order[n + 1:]:
            if pieces[k][0][0] > pieces[i][1][0] + 0.1:
                break
            if all(pieces[i][0][a] <= pieces[k][1][a] + 0.1 and pieces[k][0][a] <= pieces[i][1][a] + 0.1 for a in (1, 2)):
                group[root(k)] = root(i)
    under, whole = {}, {}
    for i, (lo, hi) in enumerate(pieces):
        r = root(i)
        under.setdefault(r, set()).update(_cells(lo, hi))
        whole.setdefault(r, []).append(i)
    return {i for r, ids in whole.items() if under[r] and under[r] <= allowed for i in ids}


def _parts(j):
    """(node, primitive, its material in small letters) of every primitive that has triangles."""
    for i, nd in enumerate(j['nodes']):
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                if 'indices' in p and 'material' in p:
                    yield i, p, str(j['materials'][p['material']].get('name', '')).lower()


def vine_pairs(path):
    """BUG-c14b1eaf: the brick walls with a vine of their own: [(wall node ids, leaf node ids)], one for each group of nodes that holds both. Read before
    the passes that cut a wall: a wall cut away whole has no node left to say the leaves were its own."""
    j = harbour_rules._read(path)[0]
    parent = {c: n for n, nd in enumerate(j['nodes']) for c in nd.get('children', ())}
    walls, leaves = {}, {}
    for i, _, mat in _parts(j):
        if 'brick' in mat:
            walls.setdefault(parent.get(i, i), set()).add(i)
        elif scenery_kinds.kind(mat) == 'tree':
            leaves.setdefault(parent.get(i, i), set()).add(i)
    return [(sorted(walls[g]), sorted(leaves[g])) for g in sorted(walls) if g in leaves]


def vines_file(path, pairs):
    """A wall takes its vines with it (loose leaves by Cinnabar's Center): a leaf triangle of a pair with none of its brick under it is not drawn; the number
    of triangles taken."""
    if not pairs:
        return 0
    j, b, start = harbour_rules._read(path)
    b, matrix = bytearray(b), dict(low_over_walked._nodes(j))

    def read(i, p):
        m = matrix[i]
        pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
        return pos, [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
    taken = 0
    for walls, leaves in pairs:
        held, mine = set(), []
        for i, p, mat in _parts(j):
            if i not in walls and i not in leaves:
                continue
            pos, idx = read(i, p)
            for t in range(0, len(idx) - 2, 3):
                ps = [pos[idx[t + q]] for q in range(3)]
                if i in leaves:
                    mine.append((i, p, t, sum(v[0] for v in ps) / 3, sum(v[2] for v in ps) / 3))
                elif 'brick' in mat and len(set(ps)) == 3:      # (an emptied primitive's one triangle of no size is no wall)
                    (x0, z0), (x1, z1) = (area_rules.cell_of(f(v[0] for v in ps), f(v[2] for v in ps)) for f in (min, max))
                    held |= {(x, z) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1)}
        gone = {}
        for i, p, t, x, z in mine:
            if not any(area_rules.cell_of(x + dx, z + dz) in held for dx in (-0.25, 0.25) for dz in (-0.25, 0.25)):
                gone.setdefault((i, id(p)), (p, set()))[1].add(t)
        for (i, _), (p, tris) in gone.items():
            idx = read(i, p)[1]
            keep = [idx[t + q] for t in range(0, len(idx) - 2, 3) if t not in tris for q in range(3)]
            taken += len(tris)
            p['indices'] = wet_rules._append(j, b, start, [(k,) for k in keep or [idx[0]] * 3], None, indices=True)
    if taken:
        b.extend(bytes((4 - (len(b) - start) % 4) % 4))
        j['buffers'][0]['byteLength'] = len(b) - start
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(binary)) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return taken


def drop_file(path, free, plants=frozenset()):
    """The file without its loose rocks and props, and without a building that stands on FireRed's trees and fences alone (`plants`); the number of
    triangles taken."""
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    taken = 0
    uses = collections.Counter(nd['mesh'] for nd in j['nodes'] if 'mesh' in nd)
    nodes = list(low_over_walked._nodes(j))

    def read(m, p):
        pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
        return pos, [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]

    def name(p):
        return j['materials'][p['material']].get('name', '') if 'material' in p else ''

    built, boxes = [], []      # every piece of building of the file, and its box
    for i, m in nodes:
        for n, p in enumerate(j['meshes'][j['nodes'][i]['mesh']]['primitives']):
            if plants and 'indices' in p and scenery_kinds.kind(name(p)) == 'building':
                pos, idx = read(m, p)
                for g in low_over_walked._pieces(pos, idx):
                    ps = [pos[idx[t + q]] for t in g for q in range(3)]
                    built.append((i, n, g))
                    boxes.append((tuple(map(min, zip(*ps))), tuple(map(max, zip(*ps)))))
    stray = {}
    for k in strays(boxes, plants):
        i, n, g = built[k]
        stray.setdefault((i, n), set()).update(g)
    for i, m in nodes:
        nd = j['nodes'][i]
        prims = [dict(p, attributes=dict(p['attributes'])) for p in j['meshes'][nd['mesh']]['primitives']]
        before = taken
        for n, p in enumerate(prims):
            if 'indices' not in p or not (may_go(name(p)) or (i, n) in stray):
                continue
            pos, idx = read(m, p)
            gone = loose(pos, idx, free, whole=scenery_kinds.kind(name(p)) == 'prop') if may_go(name(p)) else stray[(i, n)]
            if not gone:
                continue
            keep = [k for t in range(0, len(idx) - 2, 3) if t not in gone for k in idx[t:t + 3]]
            taken += len(gone)
            keep = keep or idx[:1] * 3      # (an emptied primitive keeps one triangle of no size)
            p['indices'] = wet_rules._append(j, b, start, [(k,) for k in keep], None, indices=True)
        if taken == before:
            continue
        mesh = dict(j['meshes'][nd['mesh']], primitives=prims)
        if uses[nd['mesh']] > 1:      # one thing drawn at several places: only this one loses it
            uses[nd['mesh']] -= 1
            j['meshes'].append(mesh)
            nd['mesh'] = len(j['meshes']) - 1
        else:
            j['meshes'][nd['mesh']] = mesh
    if taken:
        b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
        j['buffers'][0]['byteLength'] = len(b) - start
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(binary)) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return taken
