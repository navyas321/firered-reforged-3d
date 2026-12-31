"""Land FireRed has where Let's Go's zone is all sea (R15): the cells a layer names (layers/<zone>.json `land`, cells [x, z] in water) are made
a low islet of the zone's own ground, at the height its walked ground has, with a slope of its own sand into the water on every side that meets
water. Built as a model of Let's Go's form, so it is drawn by the same materials as the ground around."""
import math
import os
import struct
import tempfile

from PIL import Image

import made_ice
import gf2glb
import made_gates

UNITS = 100.0
REACH = 0.5      # cells: how far the sand runs out from the land
UNDER = 0.4      # cells: how far under the water's height it ends
ROUND = 0.5      # cells: the radius an outer corner of the land is rounded by
STEPS = 4        # straight pieces to a rounded corner
ATTR = (3, 4, 5, 6)      # the picture coordinates a ground may be read by


def level(zone):
    """The height of the zone's walked ground, in cells; 0 where it has none."""
    found = [zone['heights'][z][x] for z, row in enumerate(zone.get('cells', [])) for x, c in enumerate(row) if c == '.'] if 'heights' in zone else []
    return max(set(found), key=found.count) / 100 if found else 0.0


def sample(model, wanted):
    """(material, {attribute: the two rows that give a picture coordinate at (x, z) in cells}) of the model's largest flat triangle whose material
    `wanted` takes, or None."""
    best = None
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        _, cols = gf2glb.decoded(mesh)
        if 0 not in cols:
            continue
        for poly in mesh['polys']:
            source = model['materials'][poly['material']]
            if not wanted(source):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                a, b, c = ([cols[0][v][0] / UNITS, cols[0][v][2] / UNITS] for v in f[t:t + 3])
                e, g = (b[0] - a[0], b[1] - a[1]), (c[0] - a[0], c[1] - a[1])
                area = e[0] * g[1] - e[1] * g[0]
                if abs(area) < 1e-6 or (best and abs(area) <= best[0]):
                    continue
                rows = {}
                for kind in ATTR:
                    if kind in cols:
                        rows[kind] = []
                        for k in (0, 1):
                            p, q, r = (cols[kind][v][k] for v in f[t:t + 3])
                            sx = ((q - p) * g[1] - (r - p) * e[1]) / area
                            sz = ((r - p) * e[0] - (q - p) * g[0]) / area
                            rows[kind].append((sx, sz, p - sx * a[0] - sz * a[1]))
                if rows:
                    best = abs(area), poly['material'], rows
    return best and best[1:]


PATH_SIDES = ((-1, 0), (0, 1), (1, 0), (0, -1))      # west, south, east, north: the bits 1, 2, 4, 8 of a path tile's sides
MASK_SOIL = 0.01      # the blend picture's row (from its top) where it is clear: the soil whole
MASK_GRASS = 0.09      # past its leaf band: the grass whole
RIM = 0.06      # its row at the leaf rim, Let's Go's own along a way (forest001: 398 corners at 0.06)
MASK_ALONG = 0.24      # the picture's width a cell takes, as Let's Go lays it
PATH_ROUND = 0.35      # cells: the radius of a path's corner against lawn, Let's Go's ways end square with round corners (reference 124)
RIM_WIDE = 0.2      # cells: the leaf band inside a path's outline, a hand wide: the rows from the rim to clear soil at MASK_ALONG a cell


PATH_BAND = (RIM, MASK_SOIL, RIM_WIDE, MASK_ALONG, MASK_GRASS)      # (row on the outline, row inside, cells wide, width a cell, row past it)
# the cliff's rim beside a way (BUG-5e1a7c25, rule B2): the way's soil on the outline, the lawn layer, which wears the rock's ground there,
# RIM_SOFT cells inside
RIM_SOFT = 0.3
SOFT_BAND = (MASK_SOIL, MASK_GRASS, RIM_SOFT, MASK_ALONG, MASK_SOIL)
# a cave's ground laid apart is the second ground of the floor's own material (Rock Tunnel's rippled sand lies in it): Let's Go's own three
# numbers, the stone whole on the outline, the sand whole half a cell inside, the picture 0.39 of its width a cell along (BUG-5e1a7c2c)
CAVE_BAND = (0.99, 0.84, 0.5, 0.39, 0.99)


def apart_rows(rows):
    """A cave floor's picture rows with its blend read where the second ground is whole (CAVE_BAND): the rows of a ground laid apart."""
    return {**rows, 5: [(0.0, 0.0, CAVE_BAND[3] / 2), (0.0, 0.0, 1.0 - CAVE_BAND[1])], 7: ()}


def soil_rows(rows):
    """A floor's picture rows (sample) with its blend read where it is clear: the soil whole, the road of a made ground."""
    return {**rows, 5: [(0.0, 0.0, MASK_ALONG / 2), (0.0, 0.0, 1.0 - MASK_SOIL)], 7: ()}      # 7: a soil weight of 1 at every corner (model_of)


def path_tile(material, textures, materials, sides, repeat):
    """A path cell about its middle whose soil opens over the grass along each side of `sides` (PATH_SIDES' bits): four triangles from the
    middle, each side's outer corners past the leaf band where that side meets grass, and in the clear soil where not. Let's Go's own ground
    material, so the soil layer is its GroundTex01 opened by its BlendTex (make_zone: soil_mask). `repeat`: the ground pictures a cell."""
    corner = ((-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5))
    data, faces = bytearray(), []
    for side in range(4):
        band = MASK_GRASS if sides >> side & 1 else MASK_SOIL
        for x, z, v, along in ((0.0, 0.0, MASK_SOIL, 0.5), (*corner[side], band, 0.0), (*corner[(side + 1) % 4], band, 1.0)):
            faces.append(len(faces))
            uv = ((x + 0.5) * repeat, (z + 0.5) * repeat)
            data += struct.pack('<3f3f2f2f4f', x * UNITS, 0.0, z * UNITS, 0.0, 1.0, 0.0, *uv, along * MASK_ALONG, 1.0 - v, 255.0, 255.0, 255.0, 255.0)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=5, fmt=0, count=2),
             dict(type=7, fmt=0, count=4)]
    return dict(textures=textures, materials=materials, bones=[made_gates.BONE], groups=[dict(bone=0, mesh=0)],
                meshes=[dict(polys=[dict(material=material, faces=faces)], attrs=attrs, data=bytes(data))])


def ground_of(source):
    return (source.get('shader') or '').startswith('FieldGroundShader')


def sand_of(source):
    return 'sand' in (source.get('name') or '').lower()


def islet(model, cells, zone, deep=0.0):
    """A model (as gfbmdl.load gives one) of the made land over `cells`, in the zone's own cells; None where the zone's model has no ground to wear."""
    ground = sample(model, ground_of)
    if not ground:
        return None
    sand = sample(model, sand_of) or ground
    land = {tuple(c) for c in cells}
    top = level(zone)
    water = min((h for row in zone.get('heights', []) for h in row), default=0) / 100
    low = min(water, top) - UNDER
    walked = zone.get('cells', [])
    dry = lambda x, z: (x, z) in land or (0 <= z < len(walked) and 0 <= x < len(walked[z]) and walked[z][x] == '.')

    tris = {0: [], 1: []}      # 0 ground, 1 sand: lists of three corners
    # a cell's corners in order round it, each with its outward signs
    corners = ((0, 0, -1, -1), (0, 1, -1, 1), (1, 1, 1, 1), (1, 0, 1, -1))
    for x, z in sorted(land):
        lines = []      # for each corner: its points in the order of the way round, one where it is square
        for i, (cx, cz, dx, dz) in enumerate(corners):
            if dry(x + dx, z) or dry(x, z + dz) or dry(x + dx, z + dz):
                lines.append([(x + cx, top, z + cz)])
                continue
            mx, mz = x + cx - dx * ROUND, z + cz - dz * ROUND
            turns = [math.pi / 2 * k / STEPS for k in range(STEPS + 1)]
            if i % 2 == 1:      # the way round comes to this corner along z (odd) or along x (even), and leaves along the other
                arc = [(mx + dx * ROUND * math.cos(t), top, mz + dz * ROUND * math.sin(t)) for t in turns]
            else:
                arc = [(mx + dx * ROUND * math.sin(t), top, mz + dz * ROUND * math.cos(t)) for t in turns]
            lines.append(arc)
            # the sand goes round it, REACH out from the arc
            out = lambda r: (mx + (r[0] - mx) * (ROUND + REACH) / ROUND, low, mz + (r[2] - mz) * (ROUND + REACH) / ROUND)
            for p, q in zip(arc, arc[1:]):
                tris[1] += [(p, q, out(q)), (p, out(q), out(p))]
        ring = [p for line in lines for p in line]
        if len(ring) == 4:
            tris[0] += [(ring[0], ring[1], ring[2]), (ring[0], ring[2], ring[3])]
        else:
            middle = (x + 0.5, top, z + 0.5)
            tris[0] += [(middle, p, q) for p, q in zip(ring, ring[1:] + ring[:1]) if p != q]
        for i, (dx, dz) in enumerate(((-1, 0), (0, 1), (1, 0), (0, -1))):      # the sides, each between two corners
            if dry(x + dx, z + dz):
                continue
            p, q = lines[i][-1], lines[(i + 1) % 4][0]
            if p == q:
                continue
            out = lambda r: (r[0] + dx * REACH, low, r[2] + dz * REACH)
            tris[1] += [(p, q, out(q)), (p, out(q), out(p))]
        if deep:      # straight faces of the ground hanging from the cell's four sides, its picture folded down over the edge
            for i, (dx, dz) in enumerate(((-1, 0), (0, 1), (1, 0), (0, -1))):
                p, q = [(x + cx, top, z + cz) for cx, cz, _, _ in (corners[i], corners[(i + 1) % 4])]
                low_p, low_q = [(c[0], top - deep, c[2], c[0] + dx * deep, c[2] + dz * deep) for c in (p, q)]
                tris[0] += [(p, low_q, q), (p, low_p, low_q)]

    kinds = sorted(set(ground[1]) | set(sand[1]))
    data, polys = bytearray(), []
    for key, (material, rows) in ((0, ground), (1, sand)):
        faces = []
        for tri in tris[key]:
            u, v = [tri[1][i] - tri[0][i] for i in range(3)], [tri[2][i] - tri[0][i] for i in range(3)]
            n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
            if n[1] < 0:      # front side up
                tri, n = (tri[0], tri[2], tri[1]), [-i for i in n]
            length = sum(i * i for i in n) ** 0.5 or 1.0
            for corner in tri:
                at = len(data) // (4 * (6 + 2 * len(kinds)))
                values = [corner[0] * UNITS, corner[1] * UNITS, corner[2] * UNITS, *[i / length for i in n]]
                for kind in kinds:
                    row = rows.get(kind) or next(iter(rows.values()))
                    u_x, u_z = corner[3:] or (corner[0], corner[2])
                    values += [r[0] * u_x + r[1] * u_z + r[2] for r in row]
                data += struct.pack('<%df' % len(values), *values)
                faces.append(at)
        if faces:
            polys.append(dict(material=material, faces=faces))
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)] + [dict(type=k, fmt=0, count=2) for k in kinds]
    bone = dict(name='land', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))
    return dict(textures=model['textures'], materials=model['materials'], bones=[bone], groups=[dict(bone=0, mesh=0)],
                meshes=[dict(polys=polys, attrs=attrs, data=bytes(data))])



NEAR = 0.25      # cells: a flat face this near a cell's height is its ground


def under_cells(triangles_, zone, kind):
    """The number of the material that lies flat under most of the area of `zone`'s cells of floor kind `kind`; None where no cell is of it or
    nothing lies under them. `triangles_`: (material, three corners in the zone's cells, ...)."""
    rows, kinds, heights = zone.get('floor') or (), zone.get('floor_kinds', {}), zone.get('heights')
    area = {}
    for material, (a, b, c), _ in triangles_:
        x, z = int((a[0] + b[0] + c[0]) // 3), int((a[2] + b[2] + c[2]) // 3)
        if not (0 <= z < len(rows) and 0 <= x < len(rows[z])) or kinds.get(rows[z][x]) != kind:
            continue
        level = heights[z][x] / UNITS if heights else 0.0
        size = abs((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])) / 2
        if size and max(abs(p[1] - level) for p in (a, b, c)) <= NEAR:
            area[material] = area.get(material, 0.0) + size
    return max(area, key=area.get) if area else None


def pale_floor(texdir, tone=(1, 1, 1)):
    """(model materials, settings, a texture folder) of a cave's paler stone floor, of our making (made_ice.py)."""
    model, made, pictures = made_ice.pale_material(tone)
    return model, made, made_ice.saved(pictures, tempfile.mkdtemp(dir=os.path.dirname(os.path.abspath(texdir))))


def ice_sheet(settings, texdir, log):
    """(model materials, settings, a texture folder) of an ice sheet of our making (made_ice.py), for where Let's Go's files hold none. No
    picture of `settings` is read: ice is never a tint of another surface."""
    model, made, pictures = made_ice.material()
    log('world: an ice sheet is made by rule (made_ice.py): the files hold no sheet of their own')
    # beside the place's own unpacked pictures, so that they go with the work folder: in the temp root they stayed on the player's PC
    return model, made, made_ice.saved(pictures, tempfile.mkdtemp(dir=os.path.dirname(os.path.abspath(texdir))))
