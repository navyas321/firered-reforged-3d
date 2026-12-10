"""The harbour's ground rules R2 and R3 (design VERMILION-harbour-fix.md): ground where one walks, and land only where one walks.

R2  Every walkable cell has ground of its own place: a walkable sample with no Let's Go ground, or with water over it, gets a quad at walking
    height in the material of the nearest Let's Go walk surface (planks, asphalt, tile) within `REACH` cells, written as `<map>_walk.glb`; it is no
    longer a hole of the height map. Kit grass stays where the nearest surface is grass (the sample stays a hole).
R3  Land ends where walking ends: `drop_far_land` is the importer's `drop` clause for the triangles of walk surfaces (bridge, paving, walk kinds) whose
    middle lies on a FireRed water cell within two cells of a walkable cell.

Standard library, numpy (through terrain) and the importer's own readers.
"""
import json
import math
import os
import struct
import tempfile

import area_rules
import gf2glb
import scenery_kinds
import terrain
import world_fit

REACH = 6            # cells: how far the nearest walk surface may be
NEAR = 2             # cells: a water cell this close to a walkable one is what an invisible wall is made of
WALK_KINDS = ('paving', 'bridge', 'walk')


def is_walk_surface(name):
    """A material of a walk surface (planks, asphalt, tile): not grass, not a thing that stands."""
    return scenery_kinds.is_walk(name) or scenery_kinds.kind(name) in WALK_KINDS


def near_water_cells(fm, near=NEAR):
    """R3: FireRed's water cells within `near` cells of a walkable cell."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    walk = {(x, z) for z in range(h) for x in range(w) if area_rules.walkable(fm, x, z)}
    return {(x, z) for z in range(h) for x in range(w) if fm['tiles'][z][x] == 'W'
            and any((x + dx, z + dz) in walk for dx in range(-near, near + 1) for dz in range(-near, near + 1))}


def place_from_warps(fm, like):
    """E2 (LOOK-ssanne-exterior.md): where the dock stands in its town, from FireRed's own warps: for each warp of `fm` to the map `like`, its
    cell minus the cell it leads to; they must all agree. The result is the shift of the dock's root from the town's root, in cells."""
    shifts = {(wp['at'][0] - wp['to'][0], wp['at'][1] - wp['to'][1]) for wp in fm.get('warps', []) if wp['map'] == like}
    if not shifts:
        raise SystemExit('%s: no warp to %s, so the dock has no place in it' % (fm['id'], like))
    if len(shifts) > 1:
        raise SystemExit('%s: its warps to %s disagree on where the dock stands: %s' % (fm['id'], like, sorted(shifts)))
    return shifts.pop()


def town_side(fm, like):
    """E1: the edge ('up', 'down', 'left', 'right') the dock's warps to `like` are nearest to: the side its town lies on."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    at = [wp['at'] for wp in fm.get('warps', []) if wp['map'] == like]
    x, z = sum(a[0] for a in at) / len(at), sum(a[1] for a in at) / len(at)
    return min((z, 'up'), (h - 1 - z, 'down'), (x, 'left'), (w - 1 - x, 'right'))[1]


def town_backdrop(fm, side, rows=2, clear=2):
    """E1: a test on a cell (x, z): True for a cell of the town's backdrop, the `rows` rows of the dock's own map next to `side` and all
    that lies beyond that edge, but not within `clear` cells of a walkable cell (the walk stays clear)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    walk = {(x, z) for z in range(h) for x in range(w) if area_rules.walkable(fm, x, z)}

    def keep(x, z):
        on = {'up': z <= rows, 'down': z >= h - 1 - rows, 'left': x <= rows, 'right': x >= w - 1 - rows}[side]
        return on and not any((x + dx, z + dz) in walk for dx in range(-clear, clear + 1) for dz in range(-clear, clear + 1))
    return keep


def walk_cells(fm):
    """E3: the cells one walks on."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    return {(x, z) for z in range(h) for x in range(w) if area_rules.walkable(fm, x, z)}


def stands_on_walk(name, cell, walk):
    """E3: True for a part of the town that stands or lies as a thing (a fence, a lamp, a tree, a rock, a sign) whose middle cell is a walkable
    one; ground, paving, bridges and anything the table does not know stay."""
    return cell in walk and scenery_kinds.kind(name) in scenery_kinds.STANDING + ('rock',)


def drop_far_land(fm, bridge_cells=()):
    """R3: a `drop(name, c)`-style test on a cell: True for a walk-surface triangle whose middle is on such a water cell. Cells under a bridge's
    own footprint (`bridge_cells`: the cells FireRed's bridge is walked on) stay."""
    water = near_water_cells(fm) - set(bridge_cells)

    def drop(name, cell):
        return cell in water and is_walk_surface(name)
    return drop


def _read(path):
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    return json.loads(b[20:20 + n]), b, 20 + n + 8


def _accessor(j, b, start, i):
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    comp = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3}[a['type']]
    fmt = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
    size = struct.calcsize(fmt)
    stride = v.get('byteStride', size * comp)
    off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
    return [struct.unpack_from('<%d%s' % (comp, fmt), b, off + k * stride) for k in range(a['count'])]


def triangles_uv(path):
    """[(full material name, [(x, y, z) * 3], [(u, v) * 3] or None)] in the file's world, the order world_fit.glb_triangles has."""
    j, b, start = _read(path)
    out = []
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in _accessor(j, b, start, p['attributes']['POSITION'])]
                uv = _accessor(j, b, start, p['attributes']['TEXCOORD_0']) if 'TEXCOORD_0' in p['attributes'] else None
                idx = [k[0] for k in _accessor(j, b, start, p['indices'])] if 'indices' in p else list(range(len(pos)))
                name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
                for t in range(0, len(idx) - 2, 3):
                    ks = idx[t:t + 3]
                    out.append((name, [pos[k] for k in ks], [uv[k] for k in ks] if uv else None))
        for c in nd.get('children', []):
            stack.append((c, m))
    return out


def _uv_rate(tri, uv):
    """(du/dx, du/dz, dv/dx, dv/dz) of a triangle's picture over the ground, None for a triangle with no area."""
    (x0, _, z0), (x1, _, z1), (x2, _, z2) = tri
    det = (x1 - x0) * (z2 - z0) - (x2 - x0) * (z1 - z0)
    if abs(det) < 1e-9:
        return None
    rows = []
    for k in (0, 1):
        d1, d2 = uv[1][k] - uv[0][k], uv[2][k] - uv[0][k]
        rows.append(((d1 * (z2 - z0) - d2 * (z1 - z0)) / det, (d2 * (x1 - x0) - d1 * (x2 - x0)) / det))
    return rows[0][0], rows[0][1], rows[1][0], rows[1][1]


def classes(files, w, h, res):
    """{(j, i): [(y, class, full material name)]} for every drawn surface of the files, class water / standing / land."""
    layers = {}
    rates = {}
    for path in files:
        if not os.path.exists(path) or os.path.getsize(path) == 0:
            continue
        for name, tri, uv in triangles_uv(path):
            short = name.split('|')[0]
            if scenery_kinds.is_water(short):
                cls = 'water'
                if uv and name not in rates:
                    r = _uv_rate(tri, uv)
                    if r:
                        rates[name] = (r, path)
            elif scenery_kinds.kind(short) in scenery_kinds.STANDING:
                cls = 'standing'
            elif scenery_kinds.kind(short) in ('ground', 'paving', 'bridge', 'walk', 'rock') or is_walk_surface(short):
                cls = 'land'
                if uv and name not in rates:
                    r = _uv_rate(tri, uv)
                    if r:
                        rates[name] = (r, path)
            else:
                continue
            for j, i, y in terrain.cover(tri[0], tri[1], tri[2], res, w * res, h * res):
                layers.setdefault((j, i), []).append((float(y), cls, name))
    return layers, rates


def plan_walk(fm, files, grid, holes, res, cave=False, keep=()):  # `holes`: the height map's holes (what the files do not draw is known from the files themselves)
    """R2: [(cell, full material name)] for each walkable cell whose samples (more than half) have no Let's Go ground or have water over it,
    with the nearest walk surface's material within REACH; and the cells left alone because the nearest surface is grass.
    D-890 (a cave floor): the floor's surface is any land of the model's own (its rock and ground are the floor), the nearest one at whatever
    distance (a cave's floor is one model's, there is no 'too far'), and a cell with any sample of no ground is filled (MC-2 counts every one); the cells of `keep` (a ladder's opening and its rim, which the game fills
    on purpose) are not filled."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    layers, rates = classes(files, w, h, res)
    surface = {}      # cell -> material of the top land sample (walk surfaces only; grass is noted as None)
    for (j, i), items in layers.items():
        top = max(items)
        if top[1] != 'land':
            continue
        cell = (i // res, j // res)
        short = top[2].split('|')[0]
        if is_walk_surface(short) or cave:
            surface.setdefault(cell, top[2])
        elif scenery_kinds.is_grass(short):
            surface.setdefault(cell, None)
    needs = {}
    for z in range(h):
        for x in range(w):
            if not area_rules.walkable(fm, x, z) or fm['tiles'][z][x] == 'L' or (x, z) in keep:
                continue
            n = 0
            for dj in range(res):
                for di in range(res):
                    j, i = z * res + dj, x * res + di
                    items = layers.get((j, i), [])
                    top = max(items) if items else None
                    ground = any(c == 'land' for _, c, _ in items)
                    if cave:
                        n += not ground            # a cave floor: a sample with no ground under it, whatever stands there (MC-2 counts every one)
                        continue
                    if top is not None and top[1] == 'standing':
                        continue                      # a thing stands there: class B, the fill rules' (R6)
                    if not ground or (top is not None and top[1] == 'water'):
                        n += 1
            if n > (0 if cave else res * res / 2):
                needs[(x, z)] = n
    quads, grass = [], []
    for (x, z) in sorted(needs):
        best = None
        for (sx, sz), mat in surface.items():
            d = math.hypot(sx - x, sz - z)
            if (cave or d <= REACH) and (best is None or d < best[0]):
                best = (d, mat)
        if best is None or best[1] is None:
            grass.append((x, z))
        else:
            quads.append(((x, z), best[1]))
    return quads, grass, rates


def write_walk(path, quads, rates, files, grid, res, lift=0.004, levels=None):
    """`<map>_walk.glb`: one quad per cell at the walking height of its corners, in the material (picture) of the walk surface it was taken from.
    `levels` ({cell: height}): the quad lies flat at that height (the wet rules' water sheets). Returns the glb's manifest info, or None when there are no quads."""
    if not quads:
        return None
    g = gf2glb.GLB()
    tmp = tempfile.mkdtemp()
    by_mat = {}
    for cell, mat in quads:
        by_mat.setdefault(mat, []).append(cell)
    mesh_prims = []
    for n, (mat, cells) in enumerate(sorted(by_mat.items())):
        r = rates.get(mat)
        src = r[1] if r else None
        png = None
        if src:
            j, b, start = _read(src)
            m = next((m for m in j['materials'] if m.get('name') == mat), None)
            tex = m and m['pbrMetallicRoughness'].get('baseColorTexture')
            if tex is not None:
                image = j['images'][j['textures'][tex['index']]['source']]
                view = j['bufferViews'][image['bufferView']]
                png = os.path.join(tmp, 'walk%d.png' % n)
                open(png, 'wb').write(b[start + view.get('byteOffset', 0):start + view.get('byteOffset', 0) + view['byteLength']])
        mi = g.material(mat, png, False, True)
        rate = r[0] if r else (1.0, 0.0, 0.0, 1.0)
        pos, uvs, nrm, idx = [], [], [], []
        for cx, cz in cells:
            base = len(pos)
            for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)):
                x, z = cx + dx, cz + dz
                pos.append((x, (levels[(cx, cz)] if levels else terrain.sample(res, grid, x, z)) + lift, z))
                uvs.append((rate[0] * x + rate[1] * z, rate[2] * x + rate[3] * z))
                nrm.append((0.0, 1.0, 0.0))
            idx += [base, base + 2, base + 1, base, base + 3, base + 2]
        mesh_prims.append(dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nrm, 'VEC3'), TEXCOORD_0=g.acc(uvs, 'VEC2')),
                               indices=g.acc(idx, 'SCALAR', comp=5125, target=34963),
                               material=mi, mode=4))
    g.j['meshes'].append(dict(primitives=mesh_prims))
    g.j['nodes'].append(dict(name='harbour_walk', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)
    return dict(meshes=1, materials=len(g.j['materials']), images=len(g.j.get('images', [])), skipped=[])


def one_water(has_sea, ponds, sea_levels):
    """R1b / the owner's "two types of water" (12-07): a cell never gets two water surfaces. Where Let's Go's area draws its own water (a water
    file, `has_sea`) the game's flat pond sheet is not written: the pond cells' ground goes down to a bed under the sea instead, and the sea
    (Let's Go's cut-out water, with its rocks) is the one surface. Returns (ponds to write, beds to lower the ground to)."""
    if not has_sea or not ponds:
        return ponds, ponds
    under = (min(sea_levels) - 0.12) if sea_levels else None
    beds = [dict(p, level=min(p['level'], under) if under is not None else p['level']) for p in ponds]
    return [], beds
