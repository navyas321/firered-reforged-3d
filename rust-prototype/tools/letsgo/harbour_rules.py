"""The harbour's ground rules R2 and R3 (design VERMILION-harbour-fix.md): ground where one walks, and land only where one walks.

R2  Every walkable cell has ground of its own place: a walkable sample with no Let's Go ground, or with water over it, gets a quad at walking
    height in the material of the nearest Let's Go walk surface (planks, asphalt, tile) within `REACH` cells, written as `<map>_walk.glb`; it is no
    longer a hole of the height map. Kit grass stays where the nearest surface is grass (the sample stays a hole).
R3  Land ends where walking ends: `drop_far_land` is the importer's `drop` clause for the triangles of walk surfaces (bridge, paving, walk kinds) whose
    middle lies on a FireRed water cell within two cells of a walkable cell.

Standard library, numpy (through terrain) and the importer's own readers.
"""
import collections
import json
import math
import os
import struct
import tempfile

import numpy as np

import area_rules
import glb_stage
import gf2glb
import hole_outline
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


SKIRT_MATERIAL = 'block01_area09_grass01'   # the harbour's concrete block under a quay or pier: its sides are named for grass (kind ground)
LEVEL_SAME = 0.1                            # cells' walking levels this close are one level
SKIRT_STEP = 0.75                           # cells either side of a face's middle, outward from its outer edge


def skirt_over_water(name, corners, tiles, walk=None, level=None):
    """BUG-1aadb31e (the lime bar on the water): a vertical side face of the harbour's block (material `block01_area09_grass01*`, three
    corners (x, z) in cells, in a line) with a FireRed water cell beside it, judged from the face's outer edge: the cells `SKIRT_STEP` either
    side of its middle (across the line), never its middle. FireRed has no grass bank there, so the face goes.
    vermilion-pier-end: with `walk` (the cells one walks on, `walk_cells`) and `level` (a cell -> its walking height) a face between two walked cells
    whose levels lie within `LEVEL_SAME` goes too (both sides pier: the block's inside, which wore the grass picture as a lime line at the quay's end where
    the deck's two layers step); a land cell one does not walk stays, and so does a face between two levels further apart (a step)."""
    if not (name or '').lower().startswith(SKIRT_MATERIAL):
        return False
    (ax, az), (bx, bz), (cx, cz) = corners
    if abs((bx - ax) * (cz - az) - (cx - ax) * (bz - az)) > 1e-4:
        return False                                   # a flat triangle: the block's top or bottom
    ends = max(((p, q) for p in corners for q in corners), key=lambda pq: (pq[0][0] - pq[1][0]) ** 2 + (pq[0][1] - pq[1][1]) ** 2)
    (px, pz), (qx, qz) = ends
    length = math.hypot(qx - px, qz - pz)
    if length < 1e-6:
        return False
    mx, mz, nx, nz = (px + qx) / 2, (pz + qz) / 2, -(qz - pz) / length, (qx - px) / length
    sides = [area_rules.cell_of(mx + sign * SKIRT_STEP * nx, mz + sign * SKIRT_STEP * nz) for sign in (1, -1)]
    for x, z in sides:
        if 0 <= z < len(tiles) and 0 <= x < len(tiles[z]) and tiles[z][x] == 'W':
            return True
    if walk is None or level is None or not all(c in walk for c in sides):
        return False
    return abs(level(sides[0]) - level(sides[1])) <= LEVEL_SAME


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


RISE = 0.5          # cells: how far a water-kind piece rises out of the harbour sea to be a thing standing in it (a sea rock 1.14; the sea's waves 0.28)


def sea_rocks(parts, sea_names, sea_level, rise=RISE):
    """E5 (BUG-f1e51c63): the materials of a model's pieces that stand in the sea though the kinds table files them as water by their name
    (Let's Go's searock02_com, '^sea'): a water-kind material the harbour sea does not draw itself (`sea_names`: the short material names of
    `<map>_sea.glb`) whose pieces rise out of the sea (`sea_level`) by more than `rise` cells. R1 (one sea) dropped the town's water and these
    with it, while the sea's own foam rings round them (sea_00's wave_com) stayed: rings with nothing inside, all round the dock. They stand where
    Let's Go stands them, as they do in the town's own map. `parts`: world_fit.parts of the model. None for a sea with no level."""
    if sea_level is None:
        return set()
    top = {}
    for p in parts:
        y = max(v[1] for v in p['verts'])
        for m in p['mats']:
            if scenery_kinds.is_water(m) and m not in sea_names:
                top[m] = max(top.get(m, y), y)
    return {m for m, y in top.items() if y > sea_level + rise}


FLAT = 0.01         # cells: a water part no higher than this over the sea's level is the sea's own surface, not its foam
AT_SEA = 0.05       # cells: a drawn triangle this near the sea's level or under it stands in the water
BESIDE = 1.0        # cells: a foam piece lies round or along its thing: what it foams is within its box grown by this


def in_the_water(paths, level, sea_names=()):
    """E6: the middles (x, z) of the triangles of the dock's scene files `paths` that reach down to the sea (`level`): rocks, posts, quay walls.
    The materials of the sea itself (`sea_names`) are not things in it."""
    out = []
    for path in paths:
        for name, tri, _ in triangles_uv(path):
            if name.split('|')[0] in sea_names or min(v[1] for v in tri) > level + AT_SEA:
                continue
            out.append((sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3))
    return out


def lone_foam(sea_parts, drawn, level):
    """E6 (BUG-f1e51c63, BUG-18d92d0a): {(group, first)} of the harbour sea's foam pieces (its water parts that rise over its flat surface: sea_00's
    wave_com, a ring round each thing that stands in Vermilion's water, or a strip along a quay) with nothing the dock draws in the water (`drawn`,
    in_the_water) within BESIDE of the piece's own vertices: its outline. The foam round the posts of Vermilion's jetty, which the dock leaves out
    (FireRed has open water there), lay on the sea as a row of small rings; and the piece's BOX held a quay or pier triangle far from its outline,
    which kept two white outlines on open water. A ring round a piece the dock leaves out (the bridge, whole) has nothing drawn beside it: it goes.
    `sea_parts`: world_fit.parts of the sea model at the dock's root. None for a sea with no level."""
    if level is None:
        return set()
    at = {}
    for x, z in drawn:
        at.setdefault((math.floor(x / BESIDE), math.floor(z / BESIDE)), []).append((x, z))
    out = set()
    for p in sea_parts:
        if not p['mats'] or not all(scenery_kinds.is_water(m) for m in p['mats']) or max(v[1] for v in p['verts']) <= level + FLAT:
            continue
        near = False
        for v in p['verts']:
            cx, cz = math.floor(v[0] / BESIDE), math.floor(v[2] / BESIDE)
            if any((x - v[0]) ** 2 + (z - v[2]) ** 2 <= BESIDE * BESIDE for dx in (-1, 0, 1) for dz in (-1, 0, 1) for x, z in at.get((cx + dx, cz + dz), ())):
                near = True
                break
        if not near:
            out.add((p['group'], p['first']))
    return out


def in_the_water_corners(paths, level, sea_names=()):
    """BUG-2bb4ca64: the corners (x, z) of the triangles `in_the_water` names, with their middles: the points a foam triangle is measured against
    (`beside_all`). A thing is as wide as its corners, not only its middles (a wall of two big triangles has two middles)."""
    out = []
    for path in paths:
        for name, tri, _ in triangles_uv(path):
            if name.split('|')[0] in sea_names or min(v[1] for v in tri) > level + AT_SEA:
                continue
            out.append((sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3))
            out.extend((v[0], v[2]) for v in tri)
    return out


def beside_index(drawn):
    """The points `drawn` (in_the_water_corners) binned by BESIDE-sized cell, for `beside_all`."""
    at = {}
    for x, z in drawn:
        at.setdefault((math.floor(x / BESIDE), math.floor(z / BESIDE)), []).append((x, z))
    return at


def beside_all(verts, at):
    """BUG-2bb4ca64: True when EVERY corner of a foam triangle (`verts`, (x, y, z)) is within BESIDE of a point of `at` (beside_index of in_the_water_corners).
    `lone_foam` keeps a piece for one corner near a thing; a long strip or a wide sheet of the donor's wave stood out over open water from the
    one corner that touched a pier or a rock, a panel with a saw-tooth outline (S.S. Anne's dock). Only a triangle wholly beside its thing is
    a ring round it; the rest is the shore-half rule's."""
    return all(any((x - v[0]) ** 2 + (z - v[2]) ** 2 <= BESIDE * BESIDE
                   for dx in (-1, 0, 1) for dz in (-1, 0, 1)
                   for x, z in at.get((math.floor(v[0] / BESIDE) + dx, math.floor(v[2] / BESIDE) + dz), ()))
               for v in verts)


def drops_town_water(name, cell, rocks, dry):
    """R1 with E5: the dock's test on a town triangle of the water kind (material `name`, its middle on `cell`): True (dropped) for the town's
    water, which the harbour sea draws once for the dock; False (kept) for a sea rock of `rocks` (sea_rocks) off the dock's `dry` cells."""
    return not (name in rocks and cell not in dry)


def pieces_on(parts, mats, cells):
    """E5: {(group, first)} of the pieces made only of `mats` (sea_rocks) with a corner over one of `cells` (the dock's dry cells): a rock never
    stands on the pier, and goes whole (gf2glb's skip_parts), never cut at a cell's edge."""
    return {(p['group'], p['first']) for p in parts if p['mats'] and set(p['mats']) <= set(mats)
            and any(area_rules.cell_of(v[0], v[2]) in cells for v in p['verts'])}


DECK = 0.05         # tiles: the vertices of a bridge piece within this of its top are its deck


def bridge_stays_whole(material):
    """BUG-85f4b3db (the jetty's planks): True for a material of the town's bridge (`roadbrige*`). A bridge piece `bridge_pieces_off` leaves in is drawn
    WHOLE: the town's dry-cell test (a triangle's middle and corners over dry cells the pier leaves bare) is for the town's ground and cut its planks
    over the water and over the pier's cells away (276 of 1316 triangles stayed). Bridge is no standing thing and blocks no cell."""
    return bool(material) and material.split('|')[0].startswith('roadbrige')


DECK_STEP = 0.1     # tiles: the spacing of the points a bridge piece's deck is judged at


def deck_dry_share(deck, dry, step=DECK_STEP):
    """BUG-85f4b3db: the share (0..1) of the box of `deck` (its vertices) that lies over `dry` cells, measured at points `step` apart, each in the middle
    of its step (a plank's end on a cell's edge is never counted as lying over that cell: a vertex-count made a plank three cells over water, one
    end on a dry cell's edge, half dry)."""
    x0, x1 = min(v[0] for v in deck), max(v[0] for v in deck)
    z0, z1 = min(v[2] for v in deck), max(v[2] for v in deck)
    nx, nz = max(1, int(math.ceil((x1 - x0) / step - 1e-9))), max(1, int(math.ceil((z1 - z0) / step - 1e-9)))
    over = sum(1 for i in range(nx) for k in range(nz) if area_rules.cell_of(x0 + (i + 0.5) * (x1 - x0) / nx, z0 + (k + 0.5) * (z1 - z0) / nz) in dry)
    return over / (nx * nz)


def bridge_pieces_off(parts, dry, below=DECK):
    """BUG-85f4b3db: {(group, first)} of the bridge pieces (every material `roadbrige*`) whose deck does not lie MORE than half over cells the dock has
    as dry land (`dry`; FireRed's water otherwise). The town's bridge is decided WHOLE by its deck, as the sea's rocks are (pieces_on): cut triangle
    by triangle, the deck over the water went and the planks' vertical edges stayed, a row of thin spikes, and a jetty's planks ended in
    jagged cuts at a cell's edge. The deck's vertices are those within `below` of the piece's top; the deck is its box (deck_dry_share), so a stray plank
    over three water cells with one end on the jetty's edge goes with the water, and a half and half piece (a tie) goes too."""
    out = set()
    for p in parts:
        if not p['mats'] or not all(bridge_stays_whole(m) for m in p['mats']):
            continue
        top = max(v[1] for v in p['verts'])
        deck = [v for v in p['verts'] if v[1] >= top - below]
        if deck_dry_share(deck, dry) * 2 <= 1:
            out.add((p['group'], p['first']))
    return out


def partly_cut(full, kept, share=1 / 3):
    """BUG-85f4b3db: [(piece, kept, total)] of the pieces of which more than `share` but not all of the triangles were dropped (full / kept:
    {piece name: triangle count} of the model whole and as the dock draws it). A piece goes whole or stays whole: this list is empty."""
    return [(k, kept.get(k, 0), t) for k, t in sorted(full.items()) if kept.get(k, 0) > 0 and (t - kept.get(k, 0)) > share * t]


def node_triangles(path):
    """{node name: triangle count} of a scene file (what partly_cut reads)."""
    j, b, start = _read(path)
    out = {}
    for nd in j['nodes']:
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                n = len(_accessor(j, b, start, p['indices'])) // 3 if 'indices' in p else len(_accessor(j, b, start, p['attributes']['POSITION'])) // 3
                out[nd.get('name', '')] = out.get(nd.get('name', ''), 0) + n
    return out


def upward_faces(paths):
    """[(x, z) * 3] of the triangles of the scene files `paths` that face up (what a walker stands on): undecked's `tris`."""
    out = []
    for path in paths:
        for _, t, _ in triangles_uv(path):
            (x0, y0, z0), (x1, y1, z1), (x2, y2, z2) = t
            ny = (z1 - z0) * (x2 - x0) - (x1 - x0) * (z2 - z0)
            nx = (y1 - y0) * (z2 - z0) - (z1 - z0) * (y2 - y0)
            nz = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0)
            if abs(ny) > 0.5 * math.sqrt(nx * nx + ny * ny + nz * nz) > 0:
                out.append([(x0, z0), (x1, z1), (x2, z2)])
    return out


def undecked(cells, tris):
    """BUG-85f4b3db: the cells (x, z) in `cells` whose middle no triangle of `tris` ([(x, z) * 3], the upward faces of the dock's files) lies
    under: a cell one walks on with no deck."""
    binned = {}
    for t in tris:
        for x in range(int(math.floor(min(p[0] for p in t))), int(math.floor(max(p[0] for p in t))) + 1):
            for z in range(int(math.floor(min(p[1] for p in t))), int(math.floor(max(p[1] for p in t))) + 1):
                binned.setdefault((x, z), []).append(t)

    def inside(pt, t):
        (x0, z0), (x1, z1), (x2, z2) = t
        d = [(x1 - x0) * (pt[1] - z0) - (z1 - z0) * (pt[0] - x0), (x2 - x1) * (pt[1] - z1) - (z2 - z1) * (pt[0] - x1), (x0 - x2) * (pt[1] - z2) - (z0 - z2) * (pt[0] - x2)]
        return all(v >= -1e-9 for v in d) or all(v <= 1e-9 for v in d)
    return sorted(c for c in cells if not any(inside((c[0] + 0.5, c[1] + 0.5), t) for t in binned.get(c, ())))


def drop_far_land(fm, bridge_cells=()):
    """R3: a `drop(name, c)`-style test on a cell: True for a walk-surface triangle whose middle is on such a water cell. Cells under a bridge's
    own footprint (`bridge_cells`: the cells FireRed's bridge is walked on) stay."""
    water = near_water_cells(fm) - set(bridge_cells)

    def drop(name, cell):
        return cell in water and is_walk_surface(name)
    return drop


def _read(path):
    b = glb_stage.read(path)
    n = struct.unpack_from('<I', b, 12)[0]
    return json.loads(b[20:20 + n]), b, 20 + n + 8


def material_names(path):
    """The short material names (before the '|' of the picture) of a scene file: the set E5 reads from `<map>_sea.glb`."""
    return {m.get('name', '').split('|')[0] for m in _read(path)[0].get('materials', [])}


def _accessor(j, b, start, i):
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    comp = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3}[a['type']]
    fmt = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
    size = struct.calcsize(fmt)
    stride = v.get('byteStride', size * comp)
    off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
    return [struct.unpack_from('<%d%s' % (comp, fmt), b, off + k * stride) for k in range(a['count'])]


_NP_FORMAT = {5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}


def _accessor_np(j, b, start, i):
    """An accessor as an array (count, components), read straight from the file's bytes (the strides are the file's)."""
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    comp = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3}[a['type']]
    fmt = _NP_FORMAT[a['componentType']]
    size = np.dtype(fmt).itemsize
    stride = v.get('byteStride', size * comp)
    off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
    if a['count'] and off + (a['count'] - 1) * stride + comp * size > len(b):
        raise struct.error('unpack_from requires a buffer of at least %d bytes' % (off + (a['count'] - 1) * stride + comp * size))
    return np.ndarray((a['count'], comp), dtype=fmt, buffer=b, offset=off, strides=(stride, size))


def triangles_uv(path, uvset=0):
    """[(full material name, [(x, y, z) * 3], [(u, v) * 3] or None)] in the file's world, the order world_fit.glb_triangles has.
    `uvset` 1 reads TEXCOORD_1 (the donor's side picture set) in place of TEXCOORD_0.
    water-speed-3: the accessors are read as arrays and the node matrix is applied in float64 in the order the per-vertex sum always had
    (((m0 x + m1 y) + m2 z) + m3), so every coordinate and picture value is the same float as triangles_uv_reference gives."""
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
                v = _accessor_np(j, b, start, p['attributes']['POSITION']).astype(np.float64)
                x, y, z = v[:, 0], v[:, 1], v[:, 2]
                cols = [m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)]
                pos = list(zip(cols[0].tolist(), cols[1].tolist(), cols[2].tolist()))
                uv = list(zip(*[c.tolist() for c in _accessor_np(j, b, start, p['attributes']['TEXCOORD_%d' % uvset]).astype(np.float64).T])) if 'TEXCOORD_%d' % uvset in p['attributes'] else None
                idx = _accessor_np(j, b, start, p['indices'])[:, 0].tolist() if 'indices' in p else list(range(len(pos)))
                name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
                for t in range(0, len(idx) - 2, 3):
                    ks = idx[t:t + 3]
                    out.append((name, [pos[k] for k in ks], [uv[k] for k in ks] if uv else None))
        for c in nd.get('children', []):
            stack.append((c, m))
    return out


def triangles_uv_reference(path):
    """The per-element reading triangles_uv replaced (water-speed-3); the tests hold the two equal. [(full material name, [(x, y, z) * 3], [(u, v) * 3] or None)] in the file's world, the order world_fit.glb_triangles has."""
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


def picture_part(name, cave=False):
    """The part of a blended material 'A|B' that names what is drawn. Outdoors the first part, as it always was (a tree's name first is a tree's). In a cave
    (`cave`) the first part that is ground or rock by the cave's own table (the shadow table is a cave's floor, a tree's shade outdoors): Seafoam's floor
    'shadowtable02_t|grass01_r020d01...' is a floor, not a tree (cave-late-bare)."""
    parts = name.split('|')
    if cave:
        for part in parts:
            if scenery_kinds.kind(part, True) in ('ground', 'paving', 'bridge', 'walk', 'rock'):
                return part
    return parts[0]


def is_trim(picture):
    """True for a picture (PNG or KTX2 bytes) at least four times as wide as high: a strip of edge pieces (Vermilion's kerb, an orange band over a white one), never a floor's."""
    if picture[:4] == b'\xabKTX':
        w, h = struct.unpack('<2I', picture[20:28])
    elif picture[:4] == b'\x89PNG':
        w, h = struct.unpack('>2I', picture[16:24])
    else:
        return False
    return h > 0 and w >= 4 * h


def trim_materials(rates):
    """The materials of `rates` ({name: (rate, source file)}) whose picture is a trim's."""
    out, read = set(), {}
    for name, (_, path) in rates.items():
        if path not in read:
            read[path] = _read(path)
        j, b, start = read[path]
        m = next((m for m in j['materials'] if m.get('name') == name), None)
        tex = m and m.get('pbrMetallicRoughness', {}).get('baseColorTexture')
        if not tex:
            continue
        t = j['textures'][tex['index']]
        source = t.get('source', t.get('extensions', {}).get('KHR_texture_basisu', {}).get('source'))
        view = j['bufferViews'][j['images'][source]['bufferView']]
        at = start + view.get('byteOffset', 0)
        if is_trim(b[at:at + 28]):
            out.add(name)
    return out


def classes(files, w, h, res, cave=False):
    """{(j, i): [(y, class, full material name)]} for every drawn surface of the files, class water / standing / land. `cave`: a blended name is read by its
    picture part and the cave's kinds (picture_part); the default reads the first part, as the rules that call it before do."""
    layers = {}
    rates = {}
    for path in files:
        if not os.path.exists(path) or os.path.getsize(path) == 0:
            continue
        for name, tri, uv in triangles_uv(path):
            short = picture_part(name, cave)
            if scenery_kinds.is_water(short):
                cls = 'water'
                if uv and name not in rates:
                    r = _uv_rate(tri, uv)
                    if r:
                        rates[name] = (r, path)
            elif scenery_kinds.kind(short, cave) in scenery_kinds.STANDING:
                cls = 'standing'
            elif scenery_kinds.kind(short, cave) in ('ground', 'paving', 'bridge', 'walk', 'rock') or is_walk_surface(short):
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


# FireRed's two harbour posts (secondary/vermilion_city): the base of each is a block of 2x2 cells nothing passes, read row by row; the cap drawn
# above it lies over water a surfer does pass.
HARBOUR_POSTS = ((0x297, 0x2DF, 0x29F, 0x2E7), (0x2CF, 0x28E, 0x2D7, 0x2AF))


def harbour_posts(fm):
    """harbour-posts (BUG-cc58659f): [(x, z)] of the north-west cell of each post's base on `fm`."""
    if 'secondary/vermilion_city' not in (fm.get('tilesets') or []):
        return []
    w = len(fm['tiles'][0])
    c = [v & 0x3FF for v in fm['cells']]
    return [(i % w, i // w) for i in range(len(c) - w - 1) if i % w < w - 1 and (c[i], c[i + 1], c[i + w], c[i + w + 1]) in HARBOUR_POSTS]


AWNING = (0x2D4, 0x2D5, 0x2D6)      # FireRed's striped awning, three cells wide (secondary/vermilion_city); its posts are drawn on the row below


def awnings(fm):
    """gangway-awning: [(x, z)] of the left cell of each striped awning FireRed draws on `fm`: two over Vermilion's way to the S.S. ANNE, one on her dock."""
    if 'secondary/vermilion_city' not in (fm.get('tilesets') or []):
        return []
    w = len(fm['tiles'][0])
    return [(i % w, i // w) for i in range(len(fm['cells']) - 2) if i % w <= w - 3 and tuple(c & 0x3FF for c in fm['cells'][i:i + 3]) == AWNING]


def dry_cells(fm):
    """E4 (BUG-f1e51c63): the dock's cells that are not FireRed water: the cells one walks on and the pier's own blocked cells (its edges and rails,
    metatiles 0x302 / 0x303, and the gangway's top rows, Vermilion's walkway the dock shows). FireRed draws all of them as pier, none as grass."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    return {(x, z) for z in range(h) for x in range(w) if fm['tiles'][z][x] != 'W'}


def met_cells(fm, near, res):
    """BUG-10a0a278: the blocked cells ('X') holding a sample of `near` (rows of booleans on the map's sample grid: the samples R2's meeting of
    the placed buildings set down, and the ring round them, whose Let's Go ground is taken away)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = set()
    for j, row in enumerate(near):
        for i, v in enumerate(row):
            x, z = i // res, j // res
            if v and 0 <= x < w and 0 <= z < h and fm['tiles'][z][x] == 'X':
                out.add((x, z))
    return out


def deck_samples(layers):
    """bank-loose-parts: the samples (j, i) of `classes`' layers that a model's own deck covers: a piece whose picture is of the 'bridge' kind (a pier's or bridge's
    planks). Its edges stand on whole tile numbers, the walk surface's on cell boundaries half a tile off: the walk surface keeps off these samples."""
    return {k for k, items in layers.items() if any(c == 'land' and scenery_kinds.kind(n.split('|')[0]) == 'bridge' for _, c, n in items)}


def cave_floor(layers):
    """BUG-d0b4dc24 (torn pale patches): the cave's own floor picture, the one most of its floor wears: [(y, class, full material name)] per sample. A `_soil`
    layer is the soil gf2glb lays over a ground by the vertex colour: alone and opaque, as a walk quad draws it, it is a pale patch on the floor (Diglett's
    Cave round its ladder, Victory Road's 512 quads). None where no floor's material is drawn."""
    seen = collections.Counter()
    for items in layers.values():
        land = [(y, name) for y, cls, name in items if cls == 'land']
        if not land:
            continue
        top = max(y for y, _ in land)
        seen.update(name for y, name in land if y >= top - 1e-3 and not name.endswith('_soil') and scenery_kinds.kind(picture_part(name, True), True) in ('ground', 'paving'))
    return min(seen, key=lambda name: (-seen[name], name)) if seen else None


def cave_mouths(buildings):
    """BUG-7641b5a8 (route10-mouth-torn): the cells before a cave's gate (its door's row and the row south of it, a cell each side), where the model's ground
    stops short of the gate: they were left to the game's own ground, which showed there in torn brown wedges."""
    return {(int(b['tile'][0]) + dx, int(b['tile'][1]) + dz) for b in buildings if b.get('kind') == 'cave' for dx in (-1, 0, 1) for dz in (0, 1)}


def drop_gate_foot(path, door, foot, over=0.3, head=2.0):
    """BUG-7641b5a8 (route10-mouth-torn): a cave's gate moved onto FireRed's door cell keeps its foot at the height of the ledge it was modelled on, so its posts
    ended in the air over the lower ground of the way. In each `cave_gate` node standing within three cells of `door` (x, z) every connected piece is judged by its
    own lowest point: where that is more than `over` above `foot`, the piece's lowest vertices are set down to it; the top stays. A piece whose lowest point is
    over `head` above the floor is the lintel's cap or the roof and stays. Heights and places are read through the node's parents (the scene's root holds the
    model in centimetres). Returns how many vertices moved."""
    import low_over_walked      # it imports this module
    with open(path, 'rb') as f:
        raw = bytearray(f.read())
    n = struct.unpack_from('<I', raw, 12)[0]
    j, start = json.loads(bytes(raw[20:20 + n])), 28 + n
    moved = 0
    for i, m in list(low_over_walked._nodes(j)):
        node = j['nodes'][i]
        if 'cave_gate' not in (node.get('name') or '') or abs(m[1][0]) > 1e-9 or abs(m[1][2]) > 1e-9 or abs(m[1][1]) < 1e-9:
            continue
        rows, parent = [], {}

        def find(k):
            while parent.setdefault(k, k) != k:
                parent[k] = parent[parent[k]]
                k = parent[k]
            return k

        for prim in j['meshes'][node['mesh']]['primitives']:
            keys = []
            for off, a, q in scene_points(j, raw, start, m, prim):
                keys.append(tuple(round(c, 3) for c in q))
                rows.append((off, a, q, keys[-1]))
            idx = [r[0] for r in _accessor(j, bytes(raw), start, prim['indices'])] if 'indices' in prim else list(range(len(keys)))
            for t0 in range(0, len(idx) - 2, 3):
                for k in idx[t0 + 1:t0 + 3]:
                    parent[find(keys[k])] = find(keys[idx[t0]])
        if not any(abs(p[0] - door[0]) <= 3 and abs(p[2] - door[1]) <= 3 for _, _, p, _ in rows):
            continue
        pieces = collections.defaultdict(list)
        for row in rows:
            pieces[find(row[3])].append(row)
        local = (foot - m[1][3]) / m[1][1]
        for piece in pieces.values():
            low = min(p[1] for _, _, p, _ in piece)
            if not over < low - foot <= head:
                continue
            for off, a, p, _ in piece:
                if p[1] <= low + 0.05:
                    struct.pack_into('<f', raw, off + 4, local)
                    if 'min' in a:
                        a['min'][1] = min(a['min'][1], local)
                    moved += 1
    if moved:
        text = json.dumps(j, separators=(',', ':')).encode()
        text += b' ' * (-len(text) % 4)
        body = bytes(raw[20 + n:])
        with open(path, 'wb') as f:
            f.write(struct.pack('<4sII', b'glTF', 2, 20 + len(text) + len(body)) + struct.pack('<I4s', len(text), b'JSON') + text + body)
    return moved


def scene_points(j, raw, start, m, prim):
    """[(offset in `raw`, accessor, point in tiles)] of a primitive's vertices under the world matrix `m` of its node (low_over_walked._nodes). A scene file holds
    centimetres under a root that scales them onto the tiles: a rule that compares a vertex with tiles reads it here, never from the accessor alone."""
    a = j['accessors'][prim['attributes']['POSITION']]
    v = j['bufferViews'][a['bufferView']]
    step, at = v.get('byteStride', 12), start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
    out = []
    for k in range(a['count']):
        q = struct.unpack_from('<3f', raw, at + k * step)
        out.append((at + k * step, a, [m[r][0] * q[0] + m[r][1] * q[1] + m[r][2] * q[2] + m[r][3] for r in range(3)]))
    return out


def weld_cliff_lips(path, reach=0.03):
    """BUG-deb40427 (black lines along the tops of the cave walls): the model's cap and the face under it share their edge in plan but stand 0.02 apart in
    height, and the camera looks into the slit. A vertex of a `cliff` material standing no more than `reach` under another at the same x and z is raised to
    it (only the height moves). Places and heights are read through the node's parents (the scene's root holds the model in centimetres). Returns how many vertices
    moved."""
    import low_over_walked      # it imports this module
    with open(path, 'rb') as f:
        raw = bytearray(f.read())
    n = struct.unpack_from('<I', raw, 12)[0]
    j, start = json.loads(bytes(raw[20:20 + n])), 28 + n
    places = collections.defaultdict(list)      # (x, z) in tiles -> [(offset, accessor, y, (unit of height, its zero))]
    for i, m in list(low_over_walked._nodes(j)):
        node = j['nodes'][i]
        if abs(m[1][0]) > 1e-9 or abs(m[1][2]) > 1e-9 or abs(m[1][1]) < 1e-9:
            continue
        for prim in j['meshes'][node['mesh']]['primitives']:
            if not (j['materials'][prim['material']].get('name') or '').startswith('cliff'):
                continue
            for off, a, q in scene_points(j, raw, start, m, prim):
                places[(round(q[0], 3), round(q[2], 3))].append((off, a, q[1], (m[1][1], m[1][3])))
    moved = 0
    for held in places.values():
        top = max(y for _, _, y, _ in held)
        for off, a, y, (sy, ty) in held:
            if 0.005 < top - y <= reach:
                local = (top - ty) / sy
                struct.pack_into('<f', raw, off + 4, local)
                if 'max' in a:
                    a['max'][1] = max(a['max'][1], local)
                moved += 1
    if moved:
        text = json.dumps(j, separators=(',', ':')).encode()
        text += b' ' * (-len(text) % 4)
        body = bytes(raw[20 + n:])
        with open(path, 'wb') as f:
            f.write(struct.pack('<4sII', b'glTF', 2, 20 + len(text) + len(body)) + struct.pack('<I4s', len(text), b'JSON') + text + body)
    return moved


def wall_tongues(fm, quads, layers, res):
    """BUG-deb40427 (gaps at a cave wall's foot): {cell: directions} where a laid floor cell goes on half a cell under the blocked cell beside it. The model's floor
    stops short there and its wall's face stands back inside the blocked cell, so the strip between the laid floor's edge and the wall's foot showed nothing.
    A side is taken only where no sample of that half of the blocked cell has ground of the model's own."""
    laid = {cell for cell, _ in quads}
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = {}
    for x, z in sorted(laid):
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nx, nz = x + dx, z + dz
            if not (0 <= nx < w and 0 <= nz < h) or fm['tiles'][nz][nx] != 'X' or (nx, nz) in laid:
                continue
            half = range((res + 1) // 2)
            near = half if dx + dz > 0 else [res - 1 - k for k in half]
            samples = [(nz * res + (a if dx else b), nx * res + (b if dx else a)) for a in range(res) for b in near]
            if not any(cls == 'land' for s in samples for _, cls, _ in layers.get(s, ())):
                out.setdefault((x, z), []).append((dx, dz))
    return out


def tongue_quads(cx, cz, sides, four):
    """The strips `wall_tongues` adds to a laid cell: each goes on from that edge of the cell's quad `four` (corners as write_walk lays them) half a cell outward,
    at the edge's own heights, a hair under the floor."""
    (_, y0, _), (_, y1, _), (_, y2, _), (_, y3, _) = four
    edges = {(0, -1): (y0, y1), (1, 0): (y1, y2), (0, 1): (y3, y2), (-1, 0): (y0, y3)}
    out = []
    for dx, dz in sides:
        a, b = (v - 0.001 for v in edges[(dx, dz)])
        if dz:
            z0, z1 = sorted((cz + dz * 0.5, cz + dz))
            near, far = (z1, z0) if dz < 0 else (z0, z1)
            ends = {near: (a, b), far: (a, b)}
            out.append([(cx - 0.5, ends[z0][0], z0), (cx + 0.5, ends[z0][1], z0), (cx + 0.5, ends[z1][1], z1), (cx - 0.5, ends[z1][0], z1)])
        else:
            x0, x1 = sorted((cx + dx * 0.5, cx + dx))
            out.append([(x0, a, cz - 0.5), (x1, a, cz - 0.5), (x1, b, cz + 0.5), (x0, b, cz + 0.5)])
    return out


def plan_walk(fm, files, grid, holes, res, cave=False, keep=(), dry=False, bed=None, met=(), decks=None, covered=None, tongues=None, lawn=False):  # `holes`: the height map's holes (what the files do not draw is known from the files themselves)
    """R2: [(cell, full material name)] for each walkable cell with a sample that has no Let's Go ground or has water over it,
    with the nearest walk surface's material within REACH; and the cells left alone because the nearest surface is grass.
    D-890 (a cave floor): the floor's surface is any land of the model's own (its rock and ground are the floor), the nearest one at whatever
    distance (a cave's floor is one model's, there is no 'too far'), and a cell with any sample of no ground is filled (MC-2 counts every one); the cells of `keep` (a ladder's opening and its rim, which the game fills
    on purpose) are not filled.
    E4 (the S.S. ANNE dock, BUG-f1e51c63): `dry` takes every dry cell (`dry_cells`: the pier's blocked edges too), not only the walkable ones, and
    each takes the nearest walk surface at any distance, never grass: no cell of the pier is left to the game's own grass (the path to the truck,
    whose nearest Let's Go land is Vermilion's lawn, was a strip of grass on the sea); `bed` (the harbour sea's level) makes land lying under it the sea's bed (sea_00's grass floor
    at -2, seen where the sea is cut for Let's Go's own pier), not the ground of the cell over it.
    BUG-10a0a278 (Vermilion, the Fan Club's back wall): `met` are the blocked cells whose ground R2's meeting of a placed building set down
    (`met_cells`). Their Let's Go ground was taken away as a walkable cell's is, so each is laid the same way (a quad of the nearest walk
    surface, or left to the kit grass where that is grass); a blocked cell R2 did not reshape is still left to the game. Never in a cave (the
    game draws no ground on a cave's blocked cells) and never on water.
    bank-loose-parts (the pier's half cell): `decks`, a set, is filled with the samples (j, i) a model's own deck (a bridge piece) covers; `write_walk`
    draws no walk surface over them.
    BUG-ff9383fb (Vermilion's quay): `covered` (a dict, filled in place) names, for each cell laid that kept some of the town's own ground, the samples
    (dj, di) that ground covers: write_walk lays the cell over the others only, never a second layer of paving over the town's."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    layers, rates = classes(files, w, h, res)
    if decks is not None and not cave:
        decks.update(deck_samples(layers))
    if bed is not None:
        layers = {k: kept for k, v in layers.items() for kept in [[t for t in v if not (t[1] == 'land' and t[0] < bed)]] if kept}
    fill = dry_cells(fm) if dry else None
    trims = trim_materials(rates)      # BUG-ff9383fb: a kerb's strip of a picture, repeated over a floor, lays white and orange bars across the quay
    surface = {}      # cell -> material of the top land sample (walk surfaces only; grass is noted as None)
    floors = {}       # cave-floor-quads: the same, of the cells whose material is a floor's (kind ground or paving), never a cliff's
    for (j, i), items in layers.items():
        top = max(items)
        if top[1] != 'land':
            continue
        cell = (i // res, j // res)
        short = top[2].split('|')[0]
        if top[2] in trims:
            continue
        if is_walk_surface(short) or cave:
            surface.setdefault(cell, top[2])
            if cave and scenery_kinds.kind(picture_part(top[2], True), True) in ('ground', 'paving'):
                floors.setdefault(cell, top[2])
        elif scenery_kinds.is_grass(short):
            surface.setdefault(cell, top[2] if lawn else None)
    needs = {}
    roofed = area_rules.roofed_water(fm)      # BUG-1aadb31e: water under a roof: no deck
    for z in range(h):
        for x in range(w):
            laid = (not cave and (x, z) in met and fm['tiles'][z][x] != 'W')
            if not (area_rules.walkable(fm, x, z) or laid or (fill is not None and (x, z) in fill)) or fm['tiles'][z][x] == 'L' or (x, z) in keep or (x, z) in roofed:
                continue
            n = 0
            have = set()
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
                    else:
                        have.add((dj, di))
            if n > 0:
                if covered is not None and have:
                    covered[(x, z)] = have      # any sample without ground: a cell that kept some of the model's ground and lost the rest was left a bare tooth where the lost part met the water (Vermilion's quay, 12-10)
                needs[(x, z)] = n
    quads, grass = [], []
    if cave and floors:
        floor = cave_floor(layers)      # one floor, one picture: the cave's own, never the nearest patch's or its soil layer's
        surface = {cell: floor or mat for cell, mat in floors.items()}      # a hole cell's floor wears the floor's material; a cliff's is a wall's (a cave with no floor material of its own keeps the rock)
    for (x, z) in sorted(needs):
        best = None
        for (sx, sz), mat in surface.items():
            if dry and mat is None:
                continue                      # E4: the dock is pier everywhere: no cell of it is left to the kit's grass
            d = math.hypot(sx - x, sz - z)
            if (cave or dry or d <= REACH) and (best is None or d < best[0]):
                best = (d, mat)
        if best is None or best[1] is None:
            grass.append((x, z))
        else:
            quads.append(((x, z), best[1]))
    if cave and tongues is not None:
        tongues.update(wall_tongues(fm, quads, layers, res))
    return quads, grass, rates


def lawn_beside(path, fm, files, grid, holes, res):
    """Route 16's dark sheet: a walked cell with samples of no model ground, whose nearest walk surface is the model's lawn, was left to the game, which draws its own
    darker lawn there: a patch with a seam in colour. It is laid at `path` in the picture of the model's lawn beside it and its samples are no holes any more (`holes`
    is changed in place). -> (the file's manifest info or None, the cells laid)."""
    covered = {}
    quads, _, rates = plan_walk(fm, files, grid, holes, res, covered=covered, lawn=True)
    quads = [(c, m) for c, m in quads if scenery_kinds.is_grass(m.split('|')[0])]
    info = write_walk(path, quads, rates, files, grid, res, tiles=fm['tiles'], closed=WALK_CLOSED, covered=covered)
    if not info:
        return None, []
    for (cx, cz), _ in quads:
        for dj in range(res):
            for di in range(res):
                holes[cz * res + dj][cx * res + di] = False
    return info, [c for c, _ in quads]


WALK_CLOSED = 'WX'      # the tiles a walked cell's floor does not read across: water and blocked cells (the rock beside a cave floor stands high)


def corner_height(res, grid, tiles, cx, cz, dx, dz, closed='W'):
    """The height of the point of the walk quad of cell (cx, cz) at (cx + dx, cz + dz) (dx, dz = +-0.5 on the cell's edge, 0 inside it). BUG-1aadb31e (Vermilion's quay corner): where a water
    cell shares the point, the grid's samples across the shared line are the water's lowered bed (-2.62 beside the quay at 0.0), so the bilinear read
    there pulled the land's corner down into the sea (0.0 -> -1.31) and the bank face above it stood as a wedge. Such a point is read half a sample
    inside the cell instead. `closed`: the tiles that count as that water (a cave's walked floor adds 'X': the rock beside it stands high and the
    floor climbed it, Victory Road 1F: a walked cell's floor lies at its own height and joins only the cells one can walk to).
    `tiles`: the map's tiles (None: every point is read where it is)."""
    x, z = cx + dx, cz + dz
    if tiles is not None:
        sx = 1 if dx >= 0.5 - 1e-9 else -1 if dx <= -0.5 + 1e-9 else 0       # (a point inside the cell's edge, on a sample line, is read as itself)
        sz = 1 if dz >= 0.5 - 1e-9 else -1 if dz <= -0.5 + 1e-9 else 0
        near = [(cx + sx, cz + sz * k) for k in (0, 1) if sx and (k == 0 or sz)] + ([(cx, cz + sz)] if sz else [])
        if any(0 <= nz < len(tiles) and 0 <= nx < len(tiles[0]) and tiles[nz][nx] in closed for nx, nz in near):
            x, z = x - sx * 0.5 / res, z - sz * 0.5 / res
    return terrain.sample(res, grid, x, z)


CAVE_RISE_CAP = 0.3      # cave-floor-quads: the most a cave floor's quad rises inside its one cell
QUAD_OVER = 0.05      # how far a walk quad may stand over the grid at a sample inside its own cell


def quad_over_samples(res, grid, cx, cz, h):
    """True when the walk quad of cell (cx, cz) with corner heights `h` (corners in the order write_walk lays them, two triangles split on the corner
    0 to corner 2 line) stands more than QUAD_OVER over the grid at a sample inside the cell: the player stands on the grid, so he would be under it."""
    for k in range(res):
        for m in range(res):
            u, v = (k + 0.5) / res, (m + 0.5) / res
            y = h[0] + (h[1] - h[0]) * (u - v) + (h[2] - h[0]) * v if v <= u else h[0] + (h[3] - h[0]) * (v - u) + (h[2] - h[0]) * u
            if y - terrain.sample(res, grid, cx - 0.5 + u, cz - 0.5 + v) > QUAD_OVER:
                return True
    return False


def riser_faces(cx, cz, flat, size, deep):
    """one-island-slits: the upright faces of flat bed cell (cx, cz): [(a, b, low, high, out)], a and b the two ends (x, z) of the cell's side, `out` the way it looks. One toward each
    neighbour in `flat` that lies lower (down to that neighbour's height); one on each side that leaves the map (`size`), down to `deep` (nothing when the cell is no higher)."""
    y = flat[(cx, cz)]
    faces = []
    for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        n = (cx + dx, cz + dz)
        if n in flat:
            low = flat[n]
        elif size and deep is not None and not (0 <= n[0] < size[0] and 0 <= n[1] < size[1]):
            low = deep
        else:
            continue
        if y > low + 1e-3:
            faces.append(((cx + dx * .5 - dz * .5, cz + dz * .5 + dx * .5), (cx + dx * .5 + dz * .5, cz + dz * .5 - dx * .5), low, y, (dx, dz)))
    return faces


def lattice_samples(k, res):
    """The samples of a cell's row (or column) the lattice piece `k` of `write_walk` lies over: the end pieces one sample, the others the two they join."""
    return (0,) if k == 0 else (res - 1,) if k == res else (k - 1, k)


def write_walk(path, quads, rates, files, grid, res, lift=0.004, flat=None, tiles=None, risers=False, size=None, deep=None, closed='W', decks=None, cuts=None, covered=None, rise_cap=None, tongues=None):
    """`<map>_walk.glb`: one quad per cell at the walking height of its corners, in the material (picture) of the walk surface it was taken from.
    `flat` ({cell: y}): a cell in it is drawn flat at that height (a pond's bed), not at the grid's.
    `risers` (one-island-slits): between two flat cells of different heights the higher one has an upright face down to the lower, and a flat cell on the map's border (`size` =
    (width, height)) a skirt down to `deep` (the bed's deepest height) on every side that leaves the map, where the map beside has its own bed at its own height:
    no slit is left for the sea to show through (the neighbour's cell can only be as high as `deep` or higher, and the higher of the two carries the face).
    `cuts` ({cell: eased corners}, hole_outline): a flat cell's polygon has each of those corners cut across (sevii-lawn-holes: the bed ends where the lid and the bank do).
    `decks` (bank-loose-parts, `deck_samples`): the samples a model's own deck covers: a cell over some of them is laid only over the others, its quads ending exactly on
    the deck's edge (a sample line); a cell over all of them is not laid. The walking heights are the grid's, as for a whole cell.
    `rise_cap` (cave-floor-quads, a cave's floor): no quad rises more than this inside its one cell. A cell whose corners differ by more has its corners held to the band that
    starts at the lowest ground the player stands on inside it, within the cap: the floor it lays is one step of a floor, not a ramp or a sheet standing on its edge.
    `covered` (BUG-ff9383fb, `plan_walk`'s): {cell: {(dj, di)}} the samples of a cell the town's own ground covers; the cell is laid on the sample lattice
    and a piece of the lattice whose samples are all covered is not written, so no second layer of paving lies over the town's.
    Returns the glb's manifest info, or None when there are no quads."""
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
            corners = [(cx + dx, (flat[(cx, cz)] if flat and (cx, cz) in flat else corner_height(res, grid, tiles, cx, cz, dx, dz, closed) + lift), cz + dz)
                       for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5))]
            have = (covered or {}).get((cx, cz)) if not (flat and (cx, cz) in flat) else None
            under = {(a, b) for a in range(res) for b in range(res) if (cz * res + b, cx * res + a) in decks} if decks and not (flat and (cx, cz) in flat) else set()
            if under:
                # the deck carries part of this cell: a quad for each sample it does not carry, its corners on the sample lines at the grid's height
                quads_at = [[(cx - 0.5 + a / res, corner_height(res, grid, tiles, cx, cz, -0.5 + a / res, -0.5 + b / res, closed) + lift, cz - 0.5 + b / res)
                             for a, b in ((a0, b0), (a0 + 1, b0), (a0 + 1, b0 + 1), (a0, b0 + 1))]
                            for b0 in range(res) for a0 in range(res) if (a0, b0) not in under]
            elif have or (not (flat and (cx, cz) in flat) and quad_over_samples(res, grid, cx, cz, [c[1] for c in corners])):
                # The quad stands over the ground the player is stood on inside this cell (a shore: the corners read the land beside it, the cell's own
                # samples are lower): laid on the grid's own sample lattice, each vertex at the grid's height, so no sample of it is over the player.
                xs = [cx - 0.5] + [cx - 0.5 + (k + 0.5) / res for k in range(res)] + [cx + 0.5]
                zs = [cz - 0.5] + [cz - 0.5 + (k + 0.5) / res for k in range(res)] + [cz + 0.5]
                # (a point on the cell's edge beside a cell one cannot walk to is read inside the cell, as a corner is)
                edge = lambda k, n: (-0.5 if k == 0 else 0.5 if k == n - 1 else 0)
                quads_at = [[(xs[a], corner_height(res, grid, tiles, cx, cz, edge(a, len(xs)), edge(b, len(zs)), closed) + lift, zs[b])
                             for a, b in ((a0, b0), (a0 + 1, b0), (a0 + 1, b0 + 1), (a0, b0 + 1))]
                            for b0 in range(len(zs) - 1) for a0 in range(len(xs) - 1)
                            if not (have and all((m, k) in have for m in lattice_samples(b0, res) for k in lattice_samples(a0, res)))]
            else:
                quads_at = [corners]
                if cuts and flat and (cx, cz) in flat and (cx, cz) in cuts:
                    quads_at = [[(px, flat[(cx, cz)], pz) for px, pz in hole_outline.cell_outline((cx, cz), cuts[(cx, cz)])]]
            if rise_cap is not None and not (flat and (cx, cz) in flat) and max(c[1] for c in corners) - min(c[1] for c in corners) > rise_cap:
                # the band starts at the lowest ground the player stands on inside the cell (never over it, so nobody sinks into the floor), and is `rise_cap` deep
                lo = min(terrain.sample(res, grid, cx - 0.5 + (k + 0.5) / res, cz - 0.5 + (m + 0.5) / res) for k in range(res) for m in range(res)) + lift
                hi = lo + rise_cap
                quads_at = [[(x, min(hi, max(lo, y)), z) for x, y, z in four] for four in quads_at]
            if tongues and (cx, cz) in tongues:
                floor = [(cx + dx, corner_height(res, grid, tiles, cx, cz, dx, dz, closed) + lift, cz + dz) for dx, dz in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5))]
                if rise_cap is not None:
                    low = min(y for _, y, _ in floor)
                    floor = [(x, min(y, low + rise_cap), z) for x, y, z in floor]
                quads_at = quads_at + tongue_quads(cx, cz, tongues[(cx, cz)], floor)
            for four in quads_at:
                base = len(pos)
                for x, y, z in four:
                    pos.append((x, y, z))
                    uvs.append((rate[0] * x + rate[1] * z, rate[2] * x + rate[3] * z))
                    nrm.append((0.0, 1.0, 0.0))
                for k_ in range(1, len(four) - 1):      # a fan: a quad's two triangles as ever, a cut cell's three or four
                    idx += [base, base + k_ + 1, base + k_]
            for a, b, low, high, out in (riser_faces(cx, cz, flat, size, deep) if risers and flat and (cx, cz) in flat else ()):
                base = len(pos)
                for x, y, z in ((a[0], low, a[1]), (b[0], low, b[1]), (b[0], high, b[1]), (a[0], high, a[1])):
                    pos.append((x, y, z))
                    uvs.append((rate[0] * (x + z), rate[0] * y))
                    nrm.append((out[0], 0.0, out[1]))
                # the face looks out toward `out`: the winding whose normal is that way
                ex, ez = b[0] - a[0], b[1] - a[1]
                idx += [base, base + 1, base + 2, base, base + 2, base + 3] if ex * out[1] - ez * out[0] > 0 else [base, base + 2, base + 1, base, base + 3, base + 2]
        if not pos:
            continue            # the deck carries every cell of this material
        mesh_prims.append(dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nrm, 'VEC3'), TEXCOORD_0=g.acc(uvs, 'VEC2')),
                               indices=g.acc(idx, 'SCALAR', comp=5125, target=34963),
                               material=mi, mode=4))
    if not mesh_prims:
        return None
    g.j['meshes'].append(dict(primitives=mesh_prims))
    g.j['nodes'].append(dict(name='harbour_walk', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)
    return dict(meshes=1, materials=len(g.j['materials']), images=len(g.j.get('images', [])), skipped=[])


def _picture_material(j, name):
    """The first material of the parsed glb `j` that has a base colour picture and is called `name` or `name|...` (a joined material name keeps the first part's
    name where a rule writes one part alone), exact names first; None when there is none."""
    have = [m for m in j.get('materials', []) if 'baseColorTexture' in m.get('pbrMetallicRoughness', {})]
    return next((m for m in have if m.get('name') == name), None) or next((m for m in have if m.get('name', '').startswith(name + '|')), None)


def _has_picture(path, name):
    """True when the glb at `path` holds a material called `name` (or `name|...`) that has a base colour picture."""
    try:
        j, _, _ = _read(path)
    except (OSError, ValueError, KeyError):
        return False
    return _picture_material(j, name) is not None


def write_stairs(path, tops, risers, rates, files=()):
    """`<map>_stairs.glb` (CAVE-FALLS-STAIRS part S): a cave's treads. `tops`: [((x0, z0, x1, z1, y), material)] each a level quad; `risers`: [((x0, z0, x1, z1, y0, y1),
    material)] each an upright quad on the line from (x0, z0) to (x1, z1), from y0 up to y1. A material's picture is taken from `rates[material]` = (rate, source file)
    as write_walk does. A material with no rate takes the picture of the material of that name in the first of `files` that has one (Cerulean Cave's white
    stairs: a tread's material with no rate was written with no picture and drew plain white); none anywhere: a plain quad. Returns the glb's manifest info, or None
    when there is nothing to write."""
    if not tops and not risers:
        return None
    g = gf2glb.GLB()
    tmp = tempfile.mkdtemp()
    by_mat = {}
    for quad, mat in tops:
        by_mat.setdefault(mat, ([], []))[0].append(quad)
    for quad, mat in risers:
        by_mat.setdefault(mat, ([], []))[1].append(quad)
    prims = []
    named = plain = 0      # quads whose picture was found by the material's name / left with none
    for n, (mat, (flat, upright)) in enumerate(sorted(by_mat.items())):
        r = rates.get(mat)
        src = r[1] if r else next((f for f in files if _has_picture(f, mat)), None)
        named += (not r and src is not None) * (len(flat) + len(upright))
        plain += (src is None) * (len(flat) + len(upright))
        png = None
        if src:
            j, b, start = _read(src)
            m = next((m for m in j['materials'] if m.get('name') == mat), None) or _picture_material(j, mat)
            tex = m and m['pbrMetallicRoughness'].get('baseColorTexture')
            if tex is not None:
                image = j['images'][j['textures'][tex['index']]['source']]
                view = j['bufferViews'][image['bufferView']]
                png = os.path.join(tmp, 'stairs%d.png' % n)
                open(png, 'wb').write(b[start + view.get('byteOffset', 0):start + view.get('byteOffset', 0) + view['byteLength']])
        mi = g.material(mat, png, False, True)
        rate = r[0] if r else (1.0, 0.0, 0.0, 1.0)
        pos, uvs, nrm, idx = [], [], [], []
        for x0, z0, x1, z1, y in flat:
            base = len(pos)
            for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1)):
                pos.append((x, y, z))
                uvs.append((rate[0] * x + rate[1] * z, rate[2] * x + rate[3] * z))
                nrm.append((0.0, 1.0, 0.0))
            idx += [base, base + 2, base + 1, base, base + 3, base + 2]
        for x0, z0, x1, z1, y0, y1 in upright:
            base = len(pos)
            dx, dz = x1 - x0, z1 - z0
            norm = (dz, 0.0, -dx) if (dx or dz) else (0.0, 0.0, 1.0)
            for x, z, y in ((x0, z0, y0), (x1, z1, y0), (x1, z1, y1), (x0, z0, y1)):
                pos.append((x, y, z))
                uvs.append((rate[0] * x + rate[1] * z, rate[3] * y))
                nrm.append(norm)
            idx += [base, base + 1, base + 2, base, base + 2, base + 3, base, base + 2, base + 1, base, base + 3, base + 2]      # both faces: a riser is seen from either side
        prims.append(dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nrm, 'VEC3'), TEXCOORD_0=g.acc(uvs, 'VEC2')),
                          indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4))
    g.j['meshes'].append(dict(primitives=prims))
    g.j['nodes'].append(dict(name='cave_stairs', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)
    return dict(meshes=1, materials=len(g.j['materials']), images=len(g.j.get('images', [])), skipped=[], named=named, plain=plain)


def one_water(has_sea, ponds, sea_levels):
    """R1b / the owner's "two types of water" (12-07): a cell never gets two water surfaces. Where Let's Go's area draws its own water (a water
    file, `has_sea`) the game's flat pond sheet is not written: the pond cells' ground goes down to a bed under the sea instead, and the sea
    (Let's Go's cut-out water, with its rocks) is the one surface. Returns (ponds to write, beds to lower the ground to)."""
    if not has_sea or not ponds:
        return ponds, ponds
    under = (min(sea_levels) - 0.12) if sea_levels else None
    beds = [dict(p, level=min(p['level'], under) if under is not None else p['level']) for p in ponds]
    return [], beds


DECK_PAST = 0.51      # tiles: how far past the deck's cells a jetty's plank still belongs to it


def planks_onto_deck(path, dry):
    """BUG-85f4b3db (the jetty's planks, seen again in 1.3.2): the town's jetty stands half a cell off FireRed's cells, so the face at its end hung past
    the dock's deck over the water, a lone brown plank. A vertex of a bridge material (bridge_stays_whole) over water, within DECK_PAST of a `dry` cell,
    goes onto that cell's edge; the piece stays whole. Returns the number of vertices moved."""
    import low_over_walked
    import wet_rules
    j, b, start = _read(path)
    b = bytearray(b)
    moved = 0

    def onto(x, z):
        near = None
        for cx, cz in dry:
            nx, nz = min(max(x, cx - 0.5), cx + 0.5), min(max(z, cz - 0.5), cz + 0.5)
            d = max(abs(nx - x), abs(nz - z))
            if near is None or d < near[0]:
                near = (d, nx, nz)
        return near if near and 1e-6 < near[0] <= DECK_PAST else None
    for i, m in list(low_over_walked._nodes(j)):
        for p in j['meshes'][j['nodes'][i]['mesh']]['primitives']:
            mat = j['materials'][p['material']].get('name', '') if 'material' in p else ''
            if not bridge_stays_whole(mat.split('|')[0]):
                continue
            ai = p['attributes']['POSITION']
            rows = [tuple(r) for r in _accessor(j, bytes(b), start, ai)]
            n = 0
            for k, v in enumerate(rows):
                x, y, z = (m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3] for r in range(3))
                got = onto(x, z)
                if got:
                    step = low_over_walked._local(m, (got[1] - x, got[2] - z))
                    rows[k] = tuple(v[r] + step[r] for r in range(3))
                    n += 1
            if n:
                p['attributes']['POSITION'] = wet_rules._append(j, b, start, rows, ai)
                moved += n
    if moved:
        b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
        j['buffers'][0]['byteLength'] = len(b) - start
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(binary)) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return moved
