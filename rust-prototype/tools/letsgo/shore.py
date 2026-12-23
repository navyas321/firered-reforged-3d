"""shore-one-plan (design-banks-1222, D-1349): the whole shore of a map decided in one place. FireRed's tiles say where land ends: every side a water cell
shares with a cell that is not water, joined into one outline. Each SIDE of the outline (a straight run of edges between two corners) is the model's where its
own steep pieces shut it whole, else made; made sides that meet at a corner at one height and under one kind of land are one RUN and wear one material. One bed
a water body, at one height. `plan` reads and changes nothing."""
import copy
import json
import math
import struct

import glb_stage
import harbour_rules
import hole_outline
import scenery_kinds
import wet_rules

STEP = 0.25      # tiles: tops that differ by more at a shared point are a ledge: the run breaks and each face keeps its own top
SANDY, ROCKY = ('sand',), ('rock', 'cliff', 'mount', 'sevii_top')


def land_class(material):
    """'sand', 'rock', 'paving' or 'lawn' (lawn, soil and path wear earth alike) of the land's material name."""
    own = (material or '').split('|')[0].lower()
    if any(k in own for k in SANDY) and not own.startswith(('grass', 'soil')):
        return 'sand'
    if own.startswith(ROCKY):
        return 'rock'
    if scenery_kinds.kind(own) == 'paving':
        return 'paving'
    return 'lawn'


def _materials(files):
    """{material name: the first file that holds it}."""
    out = {}
    for f in files:
        for m in harbour_rules._read(f)[0].get('materials', ()):
            out.setdefault(m.get('name') or '', f)
    return out


def _named(held, own, grass=True):
    """(file, name) of a material whose own name is `own`, a picture that is no grass first; None when no file holds it (with `grass` False: nor one of grass)."""
    names = wet_rules.bed_picture_first([n for n in held if n.split('|')[0] == own])
    if names and not grass and names[0].split('|')[-1].startswith('grass'):
        return None
    return (held[names[0]], names[0]) if names else None


def material_of(cls, land, cells, files, held, level, island, tris=None):
    """The picture of a made run (rule e): what the LAND over it is decides, never the map's commonest steep material."""
    own = (land or '').split('|')[0]
    if cls == 'sand':
        got = _named(held, own)
        if got:
            return got
    near = wet_rules.bank_material(files, level, island=island, near=sorted(cells), no_props=True, tris=tris)
    whole = wet_rules.bank_material(files, level, island=island, no_props=True, tris=tris)
    if cls == 'lawn':
        earth = lambda p: p is not None and not p[1].split('|')[-1].startswith('grass') and p[1].split('|')[0] not in wet_rules.ISLAND_FLOORS
        for pick in (near, _named(held, own, grass=False) if earth(near) is False else None, whole):
            if earth(pick):
                return pick
    if cls == 'paving':
        return near or _named(held, own) or whole
    return near or whole or _named(held, own)


def _top(point, cell, fm, heights, drawn, inland):
    """The land's top at `point` of the outline (rule b): a walked cell's own outer height sample there, a blocked cell's highest drawn ground just inside."""
    x, z = cell
    res, grid = heights['res'], heights['grid']
    if fm['tiles'][z][x] == 'X':
        got = drawn(point[0] + inland[0] * 0.03, point[1] + inland[1] * 0.03)
        if got:
            return max(got)
    j, i = min(wet_rules._cell_samples(x, z, res), key=lambda s: math.hypot((s[1] + 0.5) / res - 0.5 - point[0], (s[0] + 0.5) / res - 0.5 - point[1]))
    return grid[j][i]


def _edges(fm, levels, eased):
    """Every edge of the outline: {a, b, d (from the water toward the land), water, land}; a diagonal at an eased corner has `d` the corner's."""
    tiles = fm['tiles']
    w, h = len(tiles[0]), len(tiles)
    out = []
    for cx, cz in sorted(levels):
        corners = (eased or {}).get((cx, cz), ())
        for dx, dz in ((0, -1), (1, 0), (0, 1), (-1, 0)):
            nx, nz = cx + dx, cz + dz
            if not (0 <= nx < w and 0 <= nz < h) or tiles[nz][nx] == 'W':
                continue
            mid = (cx + dx * 0.5, cz + dz * 0.5)
            ends = [(mid[0] - 0.5 * abs(dz), mid[1] - 0.5 * abs(dx)), (mid[0] + 0.5 * abs(dz), mid[1] + 0.5 * abs(dx))]
            ends = [hole_outline.eased_end(e, mid, (cx, cz), corners) for e in ends]
            out.append(dict(a=ends[0], b=ends[1], d=(dx, dz), water=(cx, cz), land=(nx, nz)))
        for sx, sz in corners:
            _, p, q = hole_outline.cut_points((cx, cz), (sx, sz))
            land = (cx + sx, cz) if hole_outline.is_land(tiles, cx + sx, cz) else (cx, cz + sz)
            out.append(dict(a=p, b=q, d=(sx, sz), water=(cx, cz), land=land))
    return out


def eased_foam(strips, tiles):
    """Rule g: the foam follows the outline round an eased corner too. `strips` (wet_rules.shore_strips' rows) with the two strips of each eased corner of
    their cell ended where the corner is cut, and one laid on the diagonal in the first one's picture."""
    cell_of = lambda s: (int(math.floor((s[0] + s[2]) / 2 + s[9][0] * 0.5 + 0.5)), int(math.floor((s[1] + s[3]) / 2 + s[9][1] * 0.5 + 0.5)))
    eased = hole_outline.eased_corners(tiles, {cell_of(s) for s in strips})
    out, corners = [], {}
    for s in strips:
        cell = cell_of(s)
        mid = ((s[0] + s[2]) / 2, (s[1] + s[3]) / 2)
        ends = [hole_outline.eased_end(e, mid, cell, eased.get(cell, ())) for e in ((s[0], s[1]), (s[2], s[3]))]
        out.append((ends[0][0], ends[0][1], ends[1][0], ends[1][1]) + tuple(s[4:]))
        for sx, sz in eased.get(cell, ()):
            if s[9] in ((-sx, 0), (0, -sz)):
                corners.setdefault((cell, (sx, sz)), s)
    for (cell, (sx, sz)), s in sorted(corners.items()):
        _, p, q = hole_outline.cut_points(cell, (sx, sz))
        out.append((p[0], p[1], q[0], q[1]) + tuple(s[4:9]) + ((-sx / math.sqrt(2), -sz / math.sqrt(2)),))
    return out


def _sides(edges):
    """The straight sides of the outline between two corners: lists of edges with one direction on one line, end to end. A diagonal is a side of its own."""
    lines = {}
    for e in edges:
        dx, dz = e['d']
        if dx and dz:
            lines[('corner', e['water'], e['d'])] = [e]
            continue
        lines.setdefault((e['d'], e['water'][0] if dx else e['water'][1]), []).append(e)
    out = []
    for key, group in sorted(lines.items(), key=repr):
        along = 1 if group[0]['d'][0] else 0
        group.sort(key=lambda e: e['water'][along])
        side = [group[0]]
        for e in group[1:]:
            if e['water'][along] - side[-1]['water'][along] == 1:
                side.append(e)
            else:
                out.append(side)
                side = [e]
        out.append(side)
    return out


def _one_quay(edges):
    """A quay's wall wears one picture (BUG-1aadb31e, Vermilion's pier: a lime strip with a brown top along the stone): on a straight side where at least as much
    is paved as lawn, the lawn's edges take the paving's class and ground (the model's lawn under the paving is no land one sees there)."""
    for side in _sides(edges):
        paved = [e for e in side if e['class'] == 'paving']
        lawn = [e for e in side if e['class'] == 'lawn']
        if lawn and paved and len(paved) >= len(lawn):
            grounds = [e['ground'] for e in paved]
            for e in lawn:
                e['class'], e['ground'] = 'paving', max(sorted(set(grounds)), key=grounds.count)


def _bodies(cells):
    return wet_rules.pond_cell_groups(cells)


def _key(p):
    return (round(p[0], 3), round(p[1], 3))


def _side_pieces(e, tri, top):
    """How a steep triangle stands to the made edge `e` whose land stands at `top`: 'band' (wholly inside the face's band: up to SIDE_REACH behind the line,
    between the bed and just over the top: the made face takes its place), 'rises' (on the line, reaching above the band: a cliff or a wall, which stays), else None."""
    (ax, az), (bx, bz) = e['a'], e['b']
    dx, dz = e['d']
    if dx and dz:
        return None
    across = [((p[0] - ax) * dx + (p[2] - az) * dz) for p in tri]
    along = [(p[2] if dx else p[0]) for p in tri]
    lo, hi = sorted((az, bz) if dx else (ax, bx))
    if min(across) < -0.1 or max(across) > wet_rules.SIDE_REACH:
        return None
    ux, uy, uz = (tri[1][i] - tri[0][i] for i in range(3))
    vx, vy, vz = (tri[2][i] - tri[0][i] for i in range(3))
    n = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)
    if abs(n[1]) / (math.sqrt(sum(c * c for c in n)) + 1e-12) >= 0.3:
        return None
    high = max(p[1] for p in tri)
    if min(along) >= lo - 0.05 and max(along) <= hi + 0.05 and high <= top + 0.05 and min(p[1] for p in tri) >= e['bottom'] - 1.0:
        return 'band'
    mid = sum(along) / 3
    return 'rises' if high > top + 0.05 and lo <= mid <= hi else None


def _walls(files):
    """The steep triangles of the files that are no water and no standing piece."""
    for f in files:
        for _, m, t in wet_rules.world_fit.glb_triangles(f, materials=True, standing=False):
            own = (m or '').split('|')[0]
            if scenery_kinds.kind(own) != 'water' and scenery_kinds.standing_piece(own) is None:
                yield t


def _wall_cells(walls):
    """{cell: [steep triangle]} by the whole part of each triangle's middle."""
    out = {}
    for t in walls:
        out.setdefault((math.floor((t[0][0] + t[1][0] + t[2][0]) / 3), math.floor((t[0][2] + t[1][2] + t[2][2]) / 3)), []).append(t)
    return out


def _walls_beside(index, e):
    """Every wall of `index` (`_wall_cells`) that `_side_pieces` could call 'rises' for `e`: all its corners stand between 0.1 on the water side and SIDE_REACH on
    the land side of the edge's line, and its middle lies along the edge, so its middle is in that rectangle."""
    (ax, az), (bx, bz), (dx, dz) = e['a'], e['b'], e['d']
    if dx and dz:
        return []
    xs = (ax - 0.1 * dx, ax + wet_rules.SIDE_REACH * dx) if dx else (ax, bx)
    zs = (az - 0.1 * dz, az + wet_rules.SIDE_REACH * dz) if dz else (az, bz)
    return [t for x in range(math.floor(min(xs) - 0.01), math.floor(max(xs) + 0.01) + 1)
            for z in range(math.floor(min(zs) - 0.01), math.floor(max(zs) + 0.01) + 1) for t in index.get((x, z), ())]


def _grounds(files):
    """(material, triangle) of the files' flat ground."""
    for f in files:
        for _, m, t in wet_rules.world_fit.glb_triangles(f, materials=True, standing=False):
            own = (m or '').split('|')[0]
            # (a made island's sand floor is the game's own picture: no Let's Go ground name, yet it is the sand at the line)
            if (wet_rules.GROUND(own) or own == 'sevii_floor_sand') and max(p[1] for p in t) - min(p[1] for p in t) < 0.3:
                yield m, t


def _ground_cells(grounds):
    """{cell (the whole parts of x and z): [(material, triangle)]} of every cell a triangle's box touches, in the list's own order."""
    out = {}
    for m, t in grounds:
        for x in range(math.floor(min(v[0] for v in t) - 0.01), math.floor(max(v[0] for v in t) + 0.01) + 1):
            for z in range(math.floor(min(v[2] for v in t) - 0.01), math.floor(max(v[2] for v in t) + 0.01) + 1):
                out.setdefault((x, z), []).append((m, t))
    return out


def _height_on(t, x, z):
    """The height of the triangle over (x, z), else None."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-9:
        return None
    u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
    v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
    if u < -1e-6 or v < -1e-6 or u + v > 1 + 1e-6:
        return None
    return u * ay + v * by + (1 - u - v) * cy


def _ground_at(index, x, z):
    """The material of the highest ground of `index` (`_ground_cells`) over (x, z), else None."""
    best = None
    for m, t in index.get((math.floor(x), math.floor(z)), ()):
        y = _height_on(t, x, z)
        if y is not None and (best is None or y > best[0]):
            best = (y, m)
    return best and best[1]


def plan(fm, files, heights, levels, land, eased=None, decked=None, island=False, deck_over=None):
    """`levels`: {water cell: its water's level}; `land`: {cell: the land's material name} (wet_rules.plan's `land`); `eased`: hole_outline.eased_corners;
    `decked(x, z)`: a pier's deck stands over the land there. Returns dict(edges, runs, beds): every edge with `source` ('model', 'made', 'none'), `tops` (at a, b)
    and `bottom`; the runs of the made edges with their `material` (file, name); `beds` {water cell: the bed's height}."""
    beds = {}
    for body in _bodies(set(levels)):
        y = round(min(levels[c] for c in body) - wet_rules.SHORE_DOWN, 3)
        beds.update((c, y) for c in body)
    drawn = wet_rules.GroundAt(files).at
    own = wet_rules.own_side_index([(m, t) for f in files for _, m, t in wet_rules.world_fit.glb_triangles(f, materials=True, standing=False)])
    edges = _edges(fm, levels, eased)
    grounds = _ground_cells(_grounds(files))
    for e in edges:
        dx, dz = e['d']
        e['bottom'] = beds[e['water']]
        e['tops'] = [_top(p, e['land'], fm, heights, drawn, (dx, dz)) for p in (e['a'], e['b'])]
        mid0 = ((e['a'][0] + e['b'][0]) / 2, (e['a'][1] + e['b'][1]) / 2)
        # the ground at the line itself; the pass's `land` where nothing is drawn there
        e['ground'] = _ground_at(grounds, mid0[0] + dx * 0.05, mid0[1] + dz * 0.05) or land.get(e['land'])
        e['class'] = land_class(e['ground'])
        mid = ((e['a'][0] + e['b'][0]) / 2, (e['a'][1] + e['b'][1]) / 2)
        hidden = decked is not None and all(decked(x + dx * 0.05, z + dz * 0.05) for x, z in (e['a'], mid, e['b']))
        # a face with a deck over both of its sides stands wholly under it: its top showed as a torn wedge between deck and water (bank-loose-parts)
        hidden = hidden or deck_over is not None and all(deck_over(x + s * dx * 0.05, z + s * dz * 0.05) for x, z in (e['a'], mid, e['b']) for s in (1, -1))
        e['source'] = 'none' if hidden or max(e['tops']) <= levels[e['water']] + 0.05 else 'made'
    for side in _sides(edges):
        wanted = [e for e in side if e['source'] == 'made']
        shut = [wet_rules.own_side_closes(own, [e['a'], e['b']], e['d'], levels[e['water']]) if e['d'][0] * e['d'][1] == 0 else None for e in wanted]
        if wanted and all(s is not None and s[0] == 'closed' for s in shut):
            for e, s in zip(wanted, shut):
                e['source'] = 'model'
                if s[1] > e['bottom'] + 0.02:      # rule f: the bed never comes up to a model wall: the made face goes on from its foot down
                    e['source'] = 'foot'
                    e['tops'] = [round(s[1], 3)] * 2
    _one_quay(edges)
    made = [e for e in edges if e['source'] == 'made']
    walls = _wall_cells(_walls(files)) if made else {}
    for e in made:
        top = max(e['tops'])
        feet = [min(p[1] for p in t) for t in _walls_beside(walls, e) if _side_pieces(e, t, top) == 'rises']
        if feet and min(feet) > levels[e['water']] + 0.02:      # the face ends at the foot of the cliff or wall that stands over it
            e['tops'] = [min(v, round(min(feet), 3)) for v in e['tops']]
    meet = {}
    for n, e in enumerate(made):
        for end, p in enumerate((e['a'], e['b'])):
            meet.setdefault(_key(p), []).append((n, end))
    parent = list(range(len(made)))

    def find(n):
        while parent[n] != n:
            parent[n] = parent[parent[n]]
            n = parent[n]
        return n
    for at in meet.values():
        for n, end in at:
            for m, other in at:
                if n < m and abs(made[n]['tops'][end] - made[m]['tops'][other]) <= STEP:
                    top = max(made[n]['tops'][end], made[m]['tops'][other])     # a slope or a small step: one upright line, at the higher top
                    made[n]['tops'][end] = made[m]['tops'][other] = top
                    if made[n]['class'] == made[m]['class']:
                        parent[find(n)] = find(m)
    groups = {}
    for n, e in enumerate(made):
        groups.setdefault(find(n), []).append(e)
    held = _materials(files)
    runs = []
    for e in edges:
        if e['source'] == 'foot':
            groups.setdefault(('foot', e['d'], e['class']), []).append(e)
    tris = wet_rules.bank_triangles(files) if groups else None      # once: every run asks of the same files, which the plan only reads
    for group in groups.values():
        cells = {e['water'] for e in group}
        lands = [e['ground'] for e in group if e['ground']]
        mat = max(sorted(set(lands)), key=lands.count) if lands else None
        runs.append(dict(source='made', edges=group, material=material_of(group[0]['class'], mat, cells, files, held, max(levels[c] for c in cells), island, tris)))
    return dict(edges=edges, runs=runs, beds=beds)


def _bed_fit(name):
    """Whether a bed may wear the material: no cliff laid flat, no lawn, no path floor."""
    own, picture = name.split('|')[0], name.split('|')[-1]
    return not (own.startswith(('cliff', 'sevii_cliff')) or picture.startswith(('grass', 'cliff')) or 'floor_path' in own) and wet_rules.bed_wears(own)


def bed_material(got, files, held, level, cells, island, land=None):
    """The picture of one water body's bed (rule f): the floor Let's Go draws under the water, else its shore's own where that is no cliff and no lawn, else sand."""
    floor = wet_rules.bank_material(files, level, bed=True, island=island)
    if floor and _bed_fit(floor[1]):
        return floor
    for run in got['runs']:
        if run['material'] and _bed_fit(run['material'][1]) and any(e['water'] in cells for e in run['edges']):
            return run['material']
    for name in wet_rules.bed_picture_first(sorted(n for n in held if 'sand' in n.split('|')[0])):
        return held[name], name
    # nothing of the files fits: the nearest land's own ground, by its name (R15: there is always one)
    near = sorted((min(math.hypot(q[0] - c[0], q[1] - c[1]) for c in cells), q) for q, m in (land or {}).items() if wet_rules.bed_wears(m.split('|')[0]))
    lawn = lambda m: m.split('|')[-1].startswith('grass') or m.startswith('grass')
    for _, q in near:
        if not lawn(land[q]):
            return held.get(land[q]), land[q]
    return floor or ((held.get(land[near[0][1]]), land[near[0][1]]) if near else None)


def unshare(path):
    """Every node gets its own mesh (and its own index list), so a cut at one place never cuts or moves the same model drawn at another (rule b: no triangle
    is judged by its middle because another node draws its mesh). True when the file was rewritten."""
    j, b, start = harbour_rules._read(path)
    seen, shared = set(), []
    for i, nd in enumerate(j['nodes']):
        if 'mesh' in nd:
            (shared.append(i) if nd['mesh'] in seen else seen.add(nd['mesh']))
    if not shared:
        return False
    b = bytearray(b)
    for i in shared:
        mesh = copy.deepcopy(j['meshes'][j['nodes'][i]['mesh']])
        for p in mesh['primitives']:
            if 'indices' in p:
                rows = [tuple(r) for r in harbour_rules._accessor(j, b, start, p['indices'])]
                p['indices'] = wet_rules._append(j, b, start, rows, p['indices'], indices=True)
        j['meshes'].append(mesh)
        j['nodes'][i]['mesh'] = len(j['meshes']) - 1
    _put(path, j, b, start)
    return True


def _put(path, j, b, start):
    b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
    j['buffers'][0]['byteLength'] = len(b) - start
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    binary = bytes(b[start:])
    head = struct.pack('<II', len(js), 0x4E4F534A) + js
    glb_stage.put(path, struct.pack('<III', 0x46546C67, 2, 12 + len(head) + 8 + len(binary)) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)


def _covered(e, tri):
    """Whether the made face of `e` stands over all of `tri`: its top runs straight from `tops[0]` at `a` to `tops[1]` at `b` (BUG-48d7ae15: under the higher end alone a
    sloped face leaves a wedge open)."""
    (ax, az), (bx, bz) = e['a'], e['b']
    ta, tb = e['tops']
    size = (bx - ax) ** 2 + (bz - az) ** 2
    return all(p[1] <= ta + (tb - ta) * max(0.0, min(1.0, ((p[0] - ax) * (bx - ax) + (p[2] - az) * (bz - az)) / size)) + 0.05 for p in tri)


def drop_behind(path, edges):
    """Rule c: the model's steep pieces wholly inside a made face's band go, so no second layer stands behind it. The number of triangles taken. The file's
    nodes each have their own mesh (`unshare`)."""
    import low_over_walked
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    taken = 0
    # (only an edge whose band holds a triangle's first corner can hold the triangle: `_side_pieces` asks every corner to be in it)
    near = {}
    for e in edges:
        (ax, az), (bx, bz), (dx, dz) = e['a'], e['b'], e['d']
        if dx and dz:
            continue
        xs = (ax - 0.1 * dx, ax + wet_rules.SIDE_REACH * dx) if dx else (min(ax, bx) - 0.05, max(ax, bx) + 0.05)
        zs = (az - 0.1 * dz, az + wet_rules.SIDE_REACH * dz) if dz else (min(az, bz) - 0.05, max(az, bz) + 0.05)
        for x in range(math.floor(min(xs) - 0.01), math.floor(max(xs) + 0.01) + 1):
            for z in range(math.floor(min(zs) - 0.01), math.floor(max(zs) + 0.01) + 1):
                near.setdefault((x, z), []).append(e)
    for i, m in list(low_over_walked._nodes(j)):
        for p in j['meshes'][j['nodes'][i]['mesh']]['primitives']:
            name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
            own = name.split('|')[0]
            if 'indices' not in p or scenery_kinds.kind(own) == 'water' or scenery_kinds.standing_piece(own) is not None:
                continue
            pos = [tuple(m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3] for r in range(3))
                   for v in harbour_rules._accessor(j, b, start, p['attributes']['POSITION'])]
            idx = [r[0] for r in harbour_rules._accessor(j, b, start, p['indices'])]
            keep = []
            for k in range(0, len(idx) - 2, 3):
                tri = [pos[idx[k + n]] for n in range(3)]
                if any(_side_pieces(e, tri, max(e['tops'])) == 'band' and _covered(e, tri) for e in near.get((math.floor(tri[0][0]), math.floor(tri[0][2])), ())):
                    taken += 1
                else:
                    keep += idx[k:k + 3]
            if len(keep) < len(idx):
                p['indices'] = wet_rules._append(j, b, start, [(v,) for v in (keep or idx[:1] * 3)], p['indices'], indices=True)
    if taken:
        _put(path, j, b, start)
    return taken


END_REACH = 0.3     # a cliff face that runs into a made face's end and stops this near its line is brought to it
END_GOES_ON = 0.5   # ... when it goes on this far into the land


def square_ends(path, edges):
    """Route 12's boardwalk (maps-read): the model's cliff faces stand a quarter of a tile off the cells the made faces stand on. A steep face that runs across a
    made face's line at one of its ends and on into the land, ending within END_REACH of the line, ends ON it: past it, it lay as a flap over the water; short of
    it, a slit led into the underside. The number of points moved (a point two triangles share counts once). The file's nodes each have their own mesh (`unshare`)."""
    import low_over_walked
    ends = [(e['a'], e['b'], e['d'], max(e['tops']), e['bottom']) for e in edges if not (e['d'][0] and e['d'][1])]
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    moved = 0
    for i, m in list(low_over_walked._nodes(j)):
        for p in j['meshes'][j['nodes'][i]['mesh']]['primitives']:
            name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
            own = name.split('|')[0]
            if 'indices' not in p or scenery_kinds.kind(own) == 'water' or scenery_kinds.standing_piece(own) is not None:
                continue
            local = harbour_rules._accessor(j, b, start, p['attributes']['POSITION'])
            pos = [tuple(m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3] for r in range(3)) for v in local]
            idx = [r[0] for r in harbour_rules._accessor(j, b, start, p['indices'])]
            to = {}
            for k in range(0, len(idx) - 2, 3):
                tri = [pos[idx[k + n]] for n in range(3)]
                for a, c, (dx, dz), top, bottom in ends:
                    across = [(v[0] - a[0]) * dx + (v[2] - a[1]) * dz for v in tri]
                    if not (min(abs(x) for x in across) <= END_REACH and max(across) >= END_GOES_ON and min(across) >= -END_REACH):
                        continue
                    along = [v[2] if dx else v[0] for v in tri]
                    if max(along) - min(along) > 0.1 or min(abs(along[0] - (a[1] if dx else a[0])), abs(along[0] - (c[1] if dx else c[0]))) > END_REACH:
                        continue
                    if max(v[1] for v in tri) > top + 0.1 or min(v[1] for v in tri) < bottom - 1.0:
                        continue
                    for n, x in enumerate(across):
                        if 1e-4 < abs(x) <= END_REACH:
                            to[idx[k + n]] = (pos[idx[k + n]][0] - x * dx, pos[idx[k + n]][1], pos[idx[k + n]][2] - x * dz)
            if not to:
                continue
            rows = [tuple(v) for v in local]
            for n, w in to.items():      # back into the node's own frame
                rows[n] = _unplaced(m, w)
            p['attributes']['POSITION'] = wet_rules._append(j, b, start, rows, p['attributes']['POSITION'])
            moved += len(set(to.values()))
    if moved:
        _put(path, j, b, start)
    return moved


def _unplaced(m, w):
    """The point of a node's own frame that its matrix `m` (rows of 4) puts at `w`."""
    r = [[m[i][k] for k in range(3)] for i in range(3)]
    d = [w[i] - m[i][3] for i in range(3)]
    det = (r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1]) - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0]) + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]))
    out = []
    for k in range(3):
        s = [row[:] for row in r]
        for i in range(3):
            s[i][k] = d[i]
        out.append((s[0][0] * (s[1][1] * s[2][2] - s[1][2] * s[2][1]) - s[0][1] * (s[1][0] * s[2][2] - s[1][2] * s[2][0])
                    + s[0][2] * (s[1][0] * s[2][1] - s[1][1] * s[2][0])) / det)
    return tuple(out)


def cut(got, files, levels):
    """Rule b and c on the files: nothing of ground stays over any water cell's water, cut at the cells' edges; the model's pieces behind a made face go.
    The files changed."""
    made = [e for e in got['edges'] if e['source'] == 'made']
    changed = []
    for f in files:
        n = unshare(f) if levels else False
        n = bool(wet_rules.cut_ground(f, dict(levels))) or n if levels else n
        n = bool(drop_behind(f, made)) or n
        n = bool(square_ends(f, made)) or n
        if n:
            changed.append(f)
    return changed


def lay(got, files, heights, bank_path, bed_path, rates, width, height, island=False, cuts=None, land=None, levels=None):
    """Writes the plan: one face an edge of the made runs into `bank_path`, the beds of `got['beds']` into `bed_path`. `rates`: wet_rules.plan's. Returns
    {'bank': the manifest info or None, 'bed': ...}."""
    groups = []
    for run in got['runs']:
        if not run['material']:
            continue
        src, name = run['material']
        rate = wet_rules.side_rate(src, name) or (1 / wet_rules.SIDE_UV, 1 / wet_rules.SIDE_UV)     # no side picture: the same rate up as along
        faces = [(e['a'], e['b'], e['tops'][0], e['tops'][1], e['bottom'], e['d']) for e in run['edges']]
        groups.append((faces, src, name, rate))
    held = _materials(files)
    rates, quads = dict(rates), []
    for body in _bodies(set(got['beds'])):
        pick = bed_material(got, files, held, max(got['beds'][c] for c in body) + wet_rules.SHORE_DOWN, body, island, land)
        if pick:
            rates[pick[1]] = ((1.0, 0.0, 0.0, 1.0), pick[0])
            quads += [(c, pick[1]) for c in sorted(body) if 0 <= c[0] < width and 0 <= c[1] < height]
    # every picture is read above, then the files are cut (a material stays in its file when its last triangle goes)
    changed = cut(got, files, levels or {})
    out = dict(bank=wet_rules.write_banks(bank_path, groups) if groups else None, bed=None, changed=changed)
    if quads:
        out['bed'] = harbour_rules.write_walk(bed_path, quads, rates, files, heights['grid'], heights['res'], flat=got['beds'], cuts=cuts)
    return out
