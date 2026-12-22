"""shore-one-plan (design-banks-1222, D-1349): the whole shore of a map decided in one place. FireRed's tiles say where land ends: every side a water cell
shares with a cell that is not water, joined into one outline. Each SIDE of the outline (a straight run of edges between two corners) is the model's where its
own steep pieces shut it whole, else made; made sides that meet at a corner at one height and under one kind of land are one RUN and wear one material. One bed
a water body, at one height. `plan` reads and changes nothing."""
import math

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


def material_of(cls, land, cells, files, held, level, island):
    """The picture of a made run (rule e): what the LAND over it is decides, never the map's commonest steep material."""
    own = (land or '').split('|')[0]
    if cls == 'sand':
        got = _named(held, own)
        if got:
            return got
    near = wet_rules.bank_material(files, level, island=island, near=sorted(cells), no_props=True)
    whole = wet_rules.bank_material(files, level, island=island, no_props=True)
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


def _bodies(cells):
    return wet_rules.pond_cell_groups(cells)


def _key(p):
    return (round(p[0], 3), round(p[1], 3))


def plan(fm, files, heights, levels, land, eased=None, decked=None, island=False):
    """`levels`: {water cell: its water's level}; `land`: {cell: the land's material name} (wet_rules.plan's `land`); `eased`: hole_outline.eased_corners;
    `decked(x, z)`: a pier's deck stands over the land there. Returns dict(edges, runs, beds): every edge with `source` ('model', 'made', 'none'), `tops` (at a, b)
    and `bottom`; the runs of the made edges with their `material` (file, name); `beds` {water cell: the bed's height}."""
    beds = {}
    for body in _bodies(set(levels)):
        y = round(min(levels[c] for c in body) - wet_rules.SHORE_DOWN, 3)
        beds.update((c, y) for c in body)
    drawn = wet_rules.GroundAt(files).at
    own = wet_rules.own_side_index([(m, t) for f in files for _, m, t in wet_rules.world_fit.glb_triangles(f, materials=True)])
    edges = _edges(fm, levels, eased)
    for e in edges:
        dx, dz = e['d']
        e['bottom'] = beds[e['water']]
        e['tops'] = [_top(p, e['land'], fm, heights, drawn, (dx, dz)) for p in (e['a'], e['b'])]
        e['class'] = land_class(land.get(e['land']))
        mid = ((e['a'][0] + e['b'][0]) / 2, (e['a'][1] + e['b'][1]) / 2)
        hidden = decked is not None and all(decked(x + dx * 0.05, z + dz * 0.05) for x, z in (e['a'], mid, e['b']))
        e['source'] = 'none' if hidden or max(e['tops']) <= levels[e['water']] + 0.05 else 'made'
    for side in _sides(edges):
        wanted = [e for e in side if e['source'] == 'made']
        if wanted and all(e['d'][0] * e['d'][1] == 0 and (wet_rules.own_side_closes(own, [e['a'], e['b']], e['d'], levels[e['water']]) or ('',))[0] == 'closed' for e in wanted):
            for e in wanted:
                e['source'] = 'model'
    made = [e for e in edges if e['source'] == 'made']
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
    for group in groups.values():
        cells = {e['water'] for e in group}
        lands = [land.get(e['land']) for e in group if land.get(e['land'])]
        mat = max(sorted(set(lands)), key=lands.count) if lands else None
        runs.append(dict(source='made', edges=group, material=material_of(group[0]['class'], mat, cells, files, held, max(levels[c] for c in cells), island)))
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
    near = [c for c, m in (land or {}).items() if wet_rules.bed_wears(m.split('|')[0])]
    if near:
        at = min(sorted(near), key=lambda q: min(math.hypot(q[0] - c[0], q[1] - c[1]) for c in cells))
        return held.get(land[at]), land[at]
    return floor


def lay(got, files, heights, bank_path, bed_path, rates, width, height, island=False, cuts=None, land=None):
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
    out = dict(bank=wet_rules.write_banks(bank_path, groups) if groups else None, bed=None)
    held = _materials(files)
    rates, quads = dict(rates), []
    for body in _bodies(set(got['beds'])):
        pick = bed_material(got, files, held, max(got['beds'][c] for c in body) + wet_rules.SHORE_DOWN, body, island, land)
        if pick:
            rates[pick[1]] = ((1.0, 0.0, 0.0, 1.0), pick[0])
            quads += [(c, pick[1]) for c in sorted(body) if 0 <= c[0] < width and 0 <= c[1] < height]
    if quads:
        out['bed'] = harbour_rules.write_walk(bed_path, quads, rates, files, heights['grid'], heights['res'], flat=got['beds'], cuts=cuts)
    return out
