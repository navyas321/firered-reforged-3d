"""The water Let's Go has no sheet for, made in its form (the water design's W5): where no water of the place's own model or its area's packs
lies over a water cell, a sheet of two triangles and, along every edge it shares with land, the white band, wearing Let's Go's own materials."""
import math
import struct

import gf2glb

UNITS = 100.0
SHEET, BAND = 'FieldWaterShader01', 'FieldWaterShader02'
# Let's Go's sheet: vertex alpha 229, 127 at its rim; one picture is 6 cells. Its band: three rows 0.20 wide, the first two lying 0.02 over the
# sheet, the third up the bank by no more than 0.19; 0.7 of a picture a cell along the shore; alpha 153.
ALPHA, RIM_ALPHA, BAND_ALPHA = 229, 127, 153
RIM_WIDE = 0.2      # of a cell: from the low alpha at a bank to the sheet's own, as Let's Go's water has it (BUG-5e1a7b92's panes)
# A fall's cells wear a copy of the sheet that runs one way: all three pictures along v at Let's Go's own current's pace (Seafoam,
# r020d0105_1 `sea_com2`), where the still sea's three cross each other on a diagonal and ran up the slope.
FALL_SHEET = '_fall'
FALL_RATE = [0, -0.25, 0, -0.125, 0, -0.225]
POND = 6      # cells: a body of water no larger keeps its full colour up to the bank
ROCK_IN = 0.1      # cells: how far a fall runs into the rock beside it in a made cave, whose face rises from the fall's own bed
ROUND = 0.35      # cells: how far a pond's outer corner is rounded off
PICTURE_CELLS = 6.0
BAND_ROWS = ((0.20, 0.15), (0.03, 0.54), (0.0, 0.85))      # (how far into the water, the picture's v)
BAND_LIFT, BAND_UP, BAND_U = 0.02, 0.19, 0.7
# A fall's band at a row is wavy and soft, as FireRed draws it (BUG-5e1a7c23): both edges move up and down the slope together, WAVE cells
# either way, a crest each CREST cells, in PIECES short pieces a crest.
WAVE, CREST, PIECES = 0.06, 0.7, 6
# A row band of a fall is not the shore's foam: the game adds the band's light (#2172), and at the shore's strength it drew near white strings
# (BUG-5e1a7bd0). Its own: (how far down the slope, the picture's v, the vertex's cover), lit in the middle and nothing at both sides, the
# picture's own soft span stretched over a quarter of a row; a quarter of the shore's strength, tinted pale blue.
FALL_ALPHA, FALL_TINT = 40, (190, 225, 255)


class Tinted(int):
    """A corner's cover with the colour of its light (model_of writes it; any other corner's is white)."""
    rgb = FALL_TINT


FALL_ROWS = ((0.27, 0.25, Tinted(0)), (0.12, 0.5, Tinted(FALL_ALPHA)), (-0.03, 0.75, Tinted(0)))
FALL_NET = 4      # how often the fall's net lies across for once along (Diamond's own foam net on its fall)
SINK = 0.12      # a sheet level with its land lies this far under it (the game's own pond sink)
# Where Let's Go keeps the water of each kind of place: {water_kind: a zone, or a pack of an area}
FROM = {'sea': dict(pack='area02/sea_00'), 'poolice': 'r020d0104_1', 'poolhanada': 't004d0101'}


def covered(model, placed, origin):
    """The cells (x, z of the zone at `origin`) whose middle a water sheet of `model` (gfbmdl.load's) lies over. `placed(bones, bone, p)`."""
    out = set()
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        cols = None
        for poly in mesh['polys']:
            if not (model['materials'][poly['material']]['shader'] or '').startswith(SHEET):
                continue
            cols = cols or gf2glb.decoded(mesh)[1]
            for t in range(0, len(poly['faces']) - 2, 3):
                a, b, c = ((p[0] / UNITS - origin[0], p[2] / UNITS - origin[1])
                           for p in (placed(model['bones'], group['bone'], cols[0][v][:3]) for v in poly['faces'][t:t + 3]))
                area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
                if abs(area) < 1e-9:
                    continue
                for x in range(int(min(a[0], b[0], c[0])), int(max(a[0], b[0], c[0])) + 1):
                    for z in range(int(min(a[1], b[1], c[1])), int(max(a[1], b[1], c[1])) + 1):
                        u = ((x + 0.5 - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (z + 0.5 - a[1])) / area
                        v = ((b[0] - a[0]) * (z + 0.5 - a[1]) - (x + 0.5 - a[0]) * (b[1] - a[1])) / area
                        if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6:
                            out.add((x, z))
    return out


def under_rocks(zone):
    """`zone` with the water running under its rocks (`searocks`) and lying in its shut pools (`pools`): the cells its ground and sheet are
    made by. The walking keeps its own."""
    rocks = {(x, z) for key in ('searocks', 'pools') for x, z in zone.get(key, ())}
    slants = zone.get('slants') or ()
    if not rocks and not slants:
        return zone
    wet = rocks | {(x, z) for x, z, _ in slants}
    out = dict(zone, cells=[''.join('~' if (x, z) in wet else c for x, c in enumerate(row)) for z, row in enumerate(zone['cells'])])
    if slants and zone.get('heights'):      # a slanting coast's cell is water at its sea's height, not at the land's
        heights = [list(row) for row in zone['heights']]
        for x, z, side in slants:
            for m, n in ((x - side, z), (x, z - 1)):
                if 0 <= n < len(heights) and 0 <= m < len(heights[n]) and zone['cells'][n][m] == '~':
                    heights[z][x] = heights[n][m]
                    break
        out['heights'] = heights
    return out


def falls_of(zone):
    """{(x, z) of a fall's cell, open or `fall_shut`: (its middle's height, what it climbs)}: a fall's cells are the zone's water on a slope."""
    import made_ground
    return made_ground.flights(zone, 'waterfall') if zone.get('floor') or zone.get('fall_shut') else {}


def levels(zone):
    """{water cell: the height its body's surface lies at}: touching cells of one height are one body, level with its own height or, where the
    land round it is no higher, SINK under the lowest of it."""
    rows, heights = zone['cells'], zone.get('heights')
    height = lambda c: heights[c[1]][c[0]] / 100 if heights else 0.0
    wet = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == '~'}
    falls = falls_of(zone)      # water above and below a fall meets it, it is no shore
    around = lambda c: ((c[0] + dx, c[1] + dz) for dx, dz in ((0, 1), (1, 0), (0, -1), (-1, 0)))
    out = {}
    for first in sorted(wet):
        if first in out:
            continue
        body, left, shore = {first}, [first], []
        while left:
            for n in around(left.pop()):
                if n in wet and height(n) == height(first):
                    if n not in body:
                        body.add(n)
                        left.append(n)
                elif n not in wet and n not in falls and 0 <= n[1] < len(rows) and 0 <= n[0] < len(rows[n[1]]):
                    if zone.get('kind') == 'cave' and rows[n[1]][n[0]] == '#' and height(n) < height(first):
                        continue      # a cave's shut cell is rock standing up, whatever height the grid says: no low shore (Ember Spa's pool)
                    shore.append(height(n) - SINK)
        # water that runs off the zone at the ground is one sheet with the next zone's: as far under as water with a shore
        if height(first) == 0 and any(x in (0, len(rows[z]) - 1) or z in (0, len(rows) - 1) for x, z in body):
            shore.append(-SINK)
        level = round(min([height(first)] + shore), 4)
        out.update({c: level for c in body})
    return out


def shapes(zone, cells, lies=None, rock=None, lean=0.5, fall=None, turns=None):
    """(sheet, band) for the water cells `cells` of `zone`: each a list of corners (position in cells, picture coordinates, alpha), three a
    triangle. The picture coordinates are the area's (the zone's origin added), as Let's Go's are. `rock` {cell: the height of its top}: shut
    cells whose side leans back `lean` of a cell from the water's floor to that top; the water and its foam run in to where the water's height
    cuts the slope. A fall's cells among `cells` slope from the water above to the water below, with no shore band at their sides; the
    band lies across them along their top line and every row line, and the pool under their foot wears it up to the last row. Their
    pictures run down the slope (v: the length along it from the block's top line), and their corners go to the list `fall` where one is
    given. The pool under a fall's foot wears its shore band along it. `turns` {a rock cell of `rock`: (a, b) toward its inner corner}:
    made_ground.faces()'s outer turns on a bed (rule W): the two water cells beside one have no shore toward it, and a fan of the
    sheet and an arc of the foam run round the rock."""
    rows, heights = zone['cells'], zone.get('heights')
    ox, oz = zone.get('origin', (0, 0))
    inside = lambda x, z: 0 <= z < len(rows) and 0 <= x < len(rows[z])
    land = lambda x, z: inside(x, z) and rows[z][x] != '~' and (x, z) not in cells      # a hot spring's cells are floor under water
    height = lambda x, z: heights[z][x] / 100 if heights else 0.0
    sheet, band, lies = [], [], lies or levels(zone)
    import made_ground      # (here: it imports this file)
    bed_under = lambda x, z: height(x, z) - (made_ground.BED if inside(x, z) and rows[z][x] == '~' else 0.0)
    rounds = []      # (the rock cell, a, b, the two water cells beside it, the fan's point, its radius at the water, the level)
    floors = [k for k in (turns or {}) if len(k) == 4]      # a floor's corner: (x, z, a, b), its arc about the cell's middle
    cut_at = {}
    for fx, fz, a, b in sorted(floors):
        beside = [(fx + a, fz), (fx, fz + b)]
        if not all(c in cells for c in beside):
            continue
        level = lies[beside[0]]
        point = (fx + 0.5 + 0.5 * a, fz + 0.5 + 0.5 * b)
        rounds.append(((fx, fz), -a, -b, beside, point, made_ground.SHORE, level, (fx + 0.5, fz + 0.5), round(min(height(fx, fz), level + BAND_UP), 4), True))
        cut_at.setdefault(beside[0], []).append(((-a, 0), point))      # each water cell beside: its side toward the floor, ending short
        cut_at.setdefault(beside[1], []).append(((0, -b), point))
    for (rx, rz), (a, b) in sorted((k, v) for k, v in (turns or {}).items() if len(k) == 2):
        beside = [(rx - a, rz), (rx, rz - b)]
        if not all(c in cells for c in beside) or (rx, rz) not in (rock or {}):
            continue
        still = next((c for c in beside if c in lies), None)      # beside a fall only the still water has a level (BUG-5e1a7c83)
        if still is None:
            continue
        level, foot = lies[still], bed_under(*still)
        top = rock[rx, rz]
        r = 1.0 - lean * min(1.0, max(0.0, (level - foot) / (top - foot))) if top > foot else 1.0
        centre = (rx + (1 if a > 0 else 0), rz + (1 if b > 0 else 0))
        rounds.append(((rx, rz), a, b, beside, (round(centre[0] - a * r, 4), round(centre[1] - b * r, 4)), r, level, centre,
                       round(min(top, level + BAND_UP), 4), False))
    falls = {c: v for c, v in falls_of(zone).items() if c in cells}
    # a pond of a few cells is all rim: faded there it was a pane with the grass showing through (BUG-5e1a7bba)
    wet = set(cells) | {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == '~'}
    pond = {c for patch in made_ground.components(wet) if len(patch) <= POND for c in patch}

    def slope(x, z):      # the water's height at the north and south edge of a fall's cell, from the head's to the foot's
        z0 = z1 = z
        while (x, z0 - 1) in falls:
            z0 -= 1
        while (x, z1 + 1) in falls:
            z1 += 1
        top = lies.get((x, z0 - 1), height(x, z0) + falls[x, z0][1] / 2)
        foot = lies.get((x, z1 + 1), height(x, z1) - falls[x, z1][1] / 2)
        return tuple(round(top - (top - foot) * (edge - z0) / (z1 + 1 - z0), 4) for edge in (z, z + 1)), z0, top
    for x, z in sorted(cells, key=lambda c: (c[1], c[0])):
        # (the rock of a round turn is no shore to the water cells beside its corner)
        open_ = {turn[0] for turn in rounds if not turn[9] and ((x, z) in turn[3] or (x, z) == (turn[0][0] - turn[1], turn[0][1] - turn[2]))}
        land_ = lambda i, k: land(i, k) and (i, k) not in open_
        sides = [(dx, dz) for dx, dz in ((0, 1), (1, 0), (0, -1), (-1, 0)) if land_(x + dx, z + dz)]
        falling, from_, high = slope(x, z) if (x, z) in falls else (None, 0, 0)
        shores, level = ([], None) if falling else (sides, lies[x, z])
        if not falling and (x, z - 1) in falls:      # the foot's foam
            shores = shores + [(0, -1)]

        def under(dx, dz, x=x, z=z, level=level):      # how far past its line the side toward (dx, dz) the water reaches
            if level is None:      # a fall: at its sides the water runs on to the rock's face, as its bed does (a strip of lawn lay open
                nx, nz = x + dx, z + dz      # half a cell wide beside the Cape Brink fall, seen through the water's edge)
                if not (dz == 0 and inside(nx, nz) and rows[nz][nx] == '#' and (nx, nz) not in falls):
                    return 0.0
                # half a cell into a cave's rock, which steps from cell to cell, cut the sheet's edge into stairs
                return ROCK_IN if zone.get('kind') == 'cave' and rock else lean
            top, foot = (rock or {}).get((x + dx, z + dz)), bed_under(x, z)      # the face leans from its foot on the bed
            return lean * (level - foot) / (top - foot) if top is not None and foot < level < top else 0.0
        out_x = lambda cx: -under(-1, 0) if cx == x else under(1, 0)
        out_z = lambda cz: -under(0, -1) if cz == z else under(0, 1)

        def corner(cx, cz):
            rim = any(land_(cx + i, cz + j) for i in (-1, 0) for j in (-1, 0))
            px, pz = round(cx + out_x(cx), 4), round(cz + out_z(cz), 4)
            y = falling[cz - z] if falling else level
            down = math.hypot(pz - from_, high - y) if falling else None
            uv = ((ox + px) * (FALL_NET if falling else 1) / PICTURE_CELLS, down / PICTURE_CELLS if falling else -(oz + pz) / PICTURE_CELLS)
            return ((px, y, pz), uv, RIM_ALPHA if rim and not falling and (x, z) not in pond else ALPHA)      # a fall has no band over its rim
        # a pond's outer corner: no other cell of the water touches it, and no rock leans over it
        round_at = lambda cx, cz: (x, z) in pond and not falling and not (rock and any((cx + i, cz + j) in rock for i in (-1, 0) for j in (-1, 0))) and sum((cx + i, cz + j) in wet for i in (-1, 0) for j in (-1, 0)) == 1
        rimmed = lambda cx, cz: corner(cx, cz)[2] == RIM_ALPHA
        # the fan's point, a corner of this cell's own edge
        mine = [turn[4] for turn in rounds if not turn[9] and (x, z) in turn[3]]
        cut_x = {round(px - x, 4) for px, _ in mine if 1e-3 < px - x < 1 - 1e-3}
        cut_z = {round(pz - z, 4) for _, pz in mine if 1e-3 < pz - z < 1 - 1e-3}
        gridded = not falling and bool(cut_x or cut_z or any(rimmed(cx, cz) for cx in (x, x + 1) for cz in (z, z + 1)))
        if gridded:
            # a cell at a bank: cut where the rim ends, so the ramp is RIM_WIDE and not the whole cell
            cut = lambda low, high: [0.0] + ([RIM_WIDE] if low else []) + ([1 - RIM_WIDE] if high else []) + [1.0]
            xs = sorted(cut_x | set(cut(rimmed(x, z) or rimmed(x, z + 1), rimmed(x + 1, z) or rimmed(x + 1, z + 1))))
            zs = sorted(cut_z | set(cut(rimmed(x, z) or rimmed(x + 1, z), rimmed(x, z + 1) or rimmed(x + 1, z + 1))))

            def inner(i, k):
                if i in (0.0, 1.0) and k in (0.0, 1.0):
                    return corner(x + int(i), z + int(k))
                px = round(x + i + (out_x(x + int(i)) if i in (0.0, 1.0) else 0), 4)
                pz = round(z + k + (out_z(z + int(k)) if k in (0.0, 1.0) else 0), 4)
                edge = (i == 0.0 and land_(x - 1, z)) or (i == 1.0 and land_(x + 1, z)) or (k == 0.0 and land_(x, z - 1)) or (k == 1.0 and land_(x, z + 1))
                return ((px, level, pz), ((ox + px) / PICTURE_CELLS, -(oz + pz) / PICTURE_CELLS), RIM_ALPHA if edge else ALPHA)
            for i, j in zip(xs, xs[1:]):
                for k, m in zip(zs, zs[1:]):
                    four = [inner(i, k), inner(i, m), inner(j, m), inner(j, k)]
                    sheet.extend([four[0], four[1], four[2], four[0], four[2], four[3]])
        ring = []
        for n, (cx, cz) in enumerate(((x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z))):
            at = corner(cx, cz)
            if not round_at(cx, cz):
                ring.append(at)
                continue
            (px, y, pz), sx, sz = at[0], 1 if cx == x else -1, 1 if cz == z else -1
            turns = (0, 30, 60, 90) if n % 2 else (90, 60, 30, 0)      # from the side the ring comes by to the side it leaves by
            for t in turns:
                qx = round(px + sx * ROUND * (1 - math.cos(math.radians(t))), 4)
                qz = round(pz + sz * ROUND * (1 - math.sin(math.radians(t))), 4)
                ring.append(((qx, y, qz), ((ox + qx) / PICTURE_CELLS, -(oz + qz) / PICTURE_CELLS), ALPHA))
        if gridded:
            ring = []
        for b, c in zip(ring[1:], ring[2:]):
            (sheet if fall is None or not falling else fall).extend([ring[0], b, c])
        if falling:      # white across the flow, its crest downhill, on the line of each of the fall's cells: its lip and its rows
            ends_x = (x + 1 + under(1, 0), x - under(-1, 0))      # east, then west: the face up

            rows_ = FALL_ROWS

            def across(px, row):
                into, v, alpha = rows_[row]
                into += WAVE * math.sin(2 * math.pi * (ox + px) / CREST)
                # (over the lip it lies flat on the head's water, not on the slope carried on up)
                y = min(falling[0] + (falling[1] - falling[0]) * into, high) + BAND_LIFT
                # the game reads the band from the picture's bottom (BUG-5e1a7bd0): written turned over, crest downhill
                return ((px, round(y, 4), round(z + into, 4)), (-BAND_U * (ox + px), round(1 - v, 2)), alpha)
            east, west = ends_x
            cuts = max(1, math.ceil((east - west) * PIECES / CREST))
            xs = [round(east + (west - east) * i / cuts, 4) for i in range(cuts + 1)]
            for right, left in zip(xs, xs[1:]):
                for row in range(len(rows_) - 1):
                    a, b, c, d = across(right, row), across(left, row), across(left, row + 1), across(right, row + 1)
                    band += [a, c, b, a, d, c]
        for dx, dz in shores:
            top = round(min(height(x + dx, z + dz), level + BAND_UP), 4)
            foot = (x + dx, z + dz) in falls
            if foot:      # on the slope, no higher up it than a shore's third row stands (BUG-5e1a7bd0: read from the bottom it holds the teeth)
                high, low = slope(x + dx, z + dz)[0]
                top = round(low + (high - low) * BAND_UP + BAND_LIFT, 4)
            along = (dz, -dx)      # the edge, walked so that the strip's face is up
            start = (x + 0.5 + 0.5 * dx - 0.5 * along[0], z + 0.5 + 0.5 * dz - 0.5 * along[1])

            # (the foam stops where a pond's corner turns away from it)
            cut = [round_at(int(start[0] + k * along[0]), int(start[1] + k * along[1])) for k in (0, 1)]
            ends = [ROUND if cut[0] else 0, 1 - ROUND if cut[1] else 1]
            for side, point_ in cut_at.get((x, z), ()):      # and where a floor's corner does
                for k in (0, 1):
                    if side == (dx, dz) and (start[0] + k * along[0], start[1] + k * along[1]) == point_:
                        cut[k], ends[k] = True, made_ground.SHORE if not k else 1 - made_ground.SHORE

            def point(end, row):
                into, v = BAND_ROWS[row]
                way = 1 if end else -1      # an end runs on under the rock at its side
                stretch = 0.0 if cut[end] else way * under(way * along[0], way * along[1])
                end = ends[end]
                px = start[0] + end * along[0] + stretch * along[0] + under(dx, dz) * dx
                pz = start[1] + end * along[1] + stretch * along[1] + under(dx, dz) * dz
                u = BAND_U * ((ox + px) * along[0] + (oz + pz) * along[1])
                if row == 2 and foot:
                    px, pz = px + dx * BAND_UP, pz + dz * BAND_UP
                px, pz = round(px, 4), round(pz, 4)
                return ((px - into * dx, top if row == 2 else round(level + BAND_LIFT, 4), pz - into * dz), (u, v), BAND_ALPHA)
            for row in (0, 1):
                a, b, c, d = point(0, row), point(1, row), point(1, row + 1), point(0, row + 1)
                band += [a, c, b, a, d, c]
    up = lambda p, q, r: (q[0][2] - p[0][2]) * (r[0][0] - p[0][0]) - (q[0][0] - p[0][0]) * (r[0][2] - p[0][2]) > 0
    for (rx, rz), a, b, beside, (px, pz), r, level, centre, top, floor_ in rounds:
        pond_ = any(c in pond for c in beside)
        uv = lambda x, z: ((ox + x) / PICTURE_CELLS, -(oz + z) / PICTURE_CELLS)
        # the arc from the face along the z line (west or east) to the face along the x line
        angles = [n * math.pi / 2 / made_ground.CHORDS for n in range(made_ground.CHORDS + 1)]
        way = lambda t, radius: (centre[0] - radius * a * math.cos(t), centre[1] - radius * b * math.sin(t))
        arc = [(round(x, 4), round(z, 4)) for x, z in (way(t, r) for t in angles)]
        corner = ((px, level, pz), uv(px, pz), RIM_ALPHA if floor_ and not pond_ else ALPHA)
        rim_ = [((x, level, z), uv(x, z), ALPHA if pond_ else RIM_ALPHA) for x, z in arc]
        for p, q in zip(rim_, rim_[1:]):
            sheet.extend([corner, p, q] if up(corner, p, q) else [corner, q, p])
        # the foam, walked as a shore's is (the rock on the same hand): its picture's place counted on from the face it leaves
        order = angles if a == b else angles[::-1]
        first = way(order[0], r)
        along = (0, -a) if order[0] == angles[0] else (b, 0)
        start = BAND_U * ((ox + first[0]) * along[0] + (oz + first[1]) * along[1])

        def point(n, row):
            into, v = BAND_ROWS[row]
            x, z = way(order[n], r + into)
            u = start + BAND_U * r * abs(order[n] - order[0])
            return ((round(x, 4), top if row == 2 else round(level + BAND_LIFT, 4), round(z, 4)), (u, v), BAND_ALPHA)
        for n in range(made_ground.CHORDS):
            for row in (0, 1):
                four = point(n, row), point(n + 1, row), point(n + 1, row + 1), point(n, row + 1)
                for t in ((four[0], four[2], four[1]), (four[0], four[3], four[2])):
                    band.extend(t if up(*t) or abs(t[0][0][0] - t[1][0][0]) + abs(t[0][0][2] - t[1][0][2]) < 1e-9 else (t[0], t[2], t[1]))
    return sheet, band


def model_of(parts, source):
    """(model, materials) in gfbmdl.load's form: one mesh of each of `parts` [(corners as shapes() gives them, a material's number in
    `source`)], wearing that material of `source` = (model, settings)."""
    theirs, settings = source
    meshes = []
    for i, (corners, _) in enumerate(parts):
        data = b''.join(struct.pack('<3f3f2f4B', x * UNITS, y * UNITS, z * UNITS, 0.0, 1.0, 0.0, u, v, *getattr(alpha, 'rgb', (255, 255, 255)), alpha)
                        for (x, y, z), (u, v), alpha in corners)
        attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=7, fmt=3, count=4)]
        meshes.append(dict(polys=[dict(material=i, faces=list(range(len(corners))))], attrs=attrs, data=data))
    model = dict(textures=theirs['textures'], materials=[theirs['materials'][at] for _, at in parts], meshes=meshes,
                 groups=[dict(bone=0, mesh=i) for i in range(len(parts))], bones=[dict(name='water', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))])
    return model, [settings[at] for _, at in parts]


def worn(model, shader):
    """The number of the first material of `model` drawn by `shader`, or None."""
    return next((i for i, m in enumerate(model['materials']) if (m['shader'] or '').startswith(shader)), None)
