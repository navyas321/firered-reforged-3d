"""route8-fence-bits: a fence piece of the fills stays on its own cell run, level on its own ground.

The fills put a donor's whole fence (up to FILL_WIDEST = 1.5 cells across) on a blocked cell, centred on it, and seat it by its lowest vertex. Two faults followed:
a quarter tile of rail and post lay over the walked cell beside the run (Route 8's (19,4)), and where the ground steps across the piece it leaned or sank.

`to_run` takes a fills file and, for each placement's fence primitives:
  * cuts every triangle at the cells' edges (a VERTICAL face as well: the clip works on the three-dimensional polygon, not on its area seen from above) and drops the pieces
    that lie over a cell of `forbidden` (the cells one walks on);
  * where the kept pieces of one placement lie over ground that differs by more than STEP, moves each part down or up so that it stands on the ground of its own cell
    (a step, not a lean: the piece is split at the cell edge, each part level).
A placement that touches no forbidden cell and no step is left exactly as it was. A mesh several placements draw is copied for the placement that changes. The new corners
take their place, normal, pictures and colour from the triangle's own (wet_rules._mix). Returns the number of triangles cut or dropped."""
import json
import math
import struct

import tile_clip
import harbour_rules
import wet_rules
import world_fit

STEP = 0.3        # a ground step over this much across one placement splits it (a quarter of a step of 0.5 is slope, not a step)
EPS = 1e-9


def _area3(corners):
    """Area of a triangle of three-dimensional corners."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = corners
    ux, uy, uz, vx, vy, vz = bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az
    return 0.5 * math.sqrt((uy * vz - uz * vy) ** 2 + (uz * vx - ux * vz) ** 2 + (ux * vy - uy * vx) ** 2)


def pieces_by_cell(corners):
    """[(cell, [weights (w0, w1, w2) of each corner of the piece])] of a triangle of world corners cut at the cells' edges, a vertical face too. A piece lying on a line between
    two cells belongs to the one area_cell gives its middle (the upper one)."""
    xs, zs = [c[0] for c in corners], [c[2] for c in corners]
    first = tuple((c[0], c[2], w) for c, w in zip(corners, ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0))))
    out = []
    for cx in range(math.floor(min(xs) + 0.5), math.floor(max(xs) + 0.5) + 1):
        for cz in range(math.floor(min(zs) + 0.5), math.floor(max(zs) + 0.5) + 1):
            poly = tile_clip._clip_polygon(first, ((0, cx - 0.5, True), (0, cx + 0.5, False), (1, cz - 0.5, True), (1, cz + 0.5, False)))
            if len(poly) < 3:
                continue
            ws = [p[2] for p in poly]
            pts = [tuple(sum(w[q] * corners[q][a] for q in range(3)) for a in range(3)) for w in ws]
            if sum(_area3((pts[0], pts[k], pts[k + 1])) for k in range(1, len(pts) - 1)) <= EPS:
                continue
            mx, mz = sum(p[0] for p in pts) / len(pts), sum(p[2] for p in pts) / len(pts)
            if tile_clip.area_cell(mx, mz) != (cx, cz):
                continue
            out.append(((cx, cz), ws))
    return out


def to_run(path, forbidden, ground, which, step=STEP, pieces=None):
    """See the module. `forbidden`: a set of cells (x, z) or a function (x, z) -> bool; `ground(x, z)`: the grid's height; `which(own material name)`. `pieces(corners)`: another way to cut a triangle than at the cells' edges ([(key, weights)] as `pieces_by_cell`; `forbidden` is then asked of the key), see `outside_boxes`."""
    is_forbidden = forbidden if callable(forbidden) else (lambda x, z: (x, z) in forbidden)
    j, b, start = harbour_rules._read(path)
    b = bytearray(b)
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    uses = {}
    for nd in j['nodes']:
        if 'mesh' in nd:
            uses[nd['mesh']] = uses.get(nd['mesh'], 0) + 1
    cut = 0
    grew = False
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        for c in nd.get('children', []):
            stack.append((c, m))
        if 'mesh' not in nd:
            continue
        prims = []
        for pi, p in enumerate(j['meshes'][nd['mesh']]['primitives']):
            name = j['materials'][p['material']].get('name', '') if 'material' in p else ''
            if which(name.split('|')[0]) and 'indices' in p:
                prims.append(pi)
        if not prims:
            continue
        plan = {}
        node_cells, ys, any_cut = {}, [], False
        for pi in prims:
            p = j['meshes'][nd['mesh']]['primitives'][pi]
            pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in harbour_rules._accessor(j, bytes(b), start, p['attributes']['POSITION'])]
            idx = [k[0] for k in harbour_rules._accessor(j, bytes(b), start, p['indices'])]
            tris = []
            for t in range(0, len(idx) - 2, 3):
                ks = idx[t:t + 3]
                corners = [pos[k] for k in ks]
                ys += [c[1] for c in corners]
                got = (pieces or pieces_by_cell)(corners)
                if not got:                       # a triangle with no area at all: left as it is
                    tris.append((ks, None))
                    continue
                kept = [(c, w) for c, w in got if not is_forbidden(*c)]
                if len(kept) != len(got):
                    any_cut = True
                for c, _ in kept:
                    node_cells[c] = ground(float(c[0]), float(c[1]))
                tris.append((ks, kept, len(got) > 1))
            plan[pi] = (pos, idx, tris)
        stepped = len(node_cells) > 1 and max(node_cells.values()) - min(node_cells.values()) > step
        if not any_cut and not stepped:
            continue
        base = min(ys)
        # this placement gets a mesh of its own: its primitives take new index and attribute lists, the file's other placements keep the old ones
        if uses[nd['mesh']] > 1:
            uses[nd['mesh']] -= 1
            mesh = json.loads(json.dumps(j['meshes'][nd['mesh']]))
            j['meshes'].append(mesh)
            nd['mesh'] = len(j['meshes']) - 1
            uses[nd['mesh']] = 1
        mesh = j['meshes'][nd['mesh']]
        sy = m[1][1] if m[1][1] else 1.0
        for pi in prims:
            p = mesh['primitives'][pi]
            pos, idx, tris = plan[pi]
            n_old = len(pos)
            keep, made = [], []

            def vertex(ks, ws, dy):
                made.append((ks, ws, dy))
                return n_old + len(made) - 1
            for tri in tris:
                if tri[1] is None:
                    keep += tri[0]
                    continue
                ks, kept, split = tri
                whole = len(kept) == 1 and not split
                if whole and not stepped:
                    keep += ks
                    continue
                cut += 1
                for cell, ws in kept:
                    dy = (node_cells[cell] - base) / sy if stepped else 0.0
                    ids = [vertex(ks, w, dy) for w in ws]
                    for k in range(1, len(ids) - 1):
                        keep += [ids[0], ids[k], ids[k + 1]]
            if made:
                for key, ai in sorted(p['attributes'].items()):
                    rows = wet_rules._rows(j, bytes(b), start, ai)
                    a = j['accessors'][ai]
                    floats = a['componentType'] == 5126 or a.get('normalized', False)
                    add = []
                    for ks, ws, dy in made:
                        r = wet_rules._mix(rows, ks, ws, normal=key == 'NORMAL', floats=floats)
                        if key == 'POSITION':
                            r = (r[0], r[1] + dy, r[2])
                        add.append(r)
                    rows = rows + add
                    if floats and a['componentType'] != 5126:
                        rows = [tuple(int(round(v)) for v in r) for r in rows]
                    p['attributes'][key] = wet_rules._append(j, b, start, rows, ai)
            p['indices'] = wet_rules._append(j, b, start, [(k,) for k in keep], None, indices=True)
            grew = True
    if grew:
        b.extend(b'\0' * ((4 - (len(b) - start) % 4) % 4))
        j['buffers'][0]['byteLength'] = len(b) - start
        js = json.dumps(j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        binary = bytes(b[start:])
        head = struct.pack('<II', len(js), 0x4E4F534A) + js
        total = 12 + len(head) + 8 + len(binary)
        open(path, 'wb').write(struct.pack('<III', 0x46546C67, 2, total) + head + struct.pack('<II', len(binary), 0x004E4942) + binary)
    return cut


def outside_samples(marked):
    """A `pieces` for `to_run` that cuts a triangle at the importer's fine grid (world_fit.SUB samples a cell, a sample's square: ((sx) / SUB - 0.5 .. (sx + 1) / SUB - 0.5), a
    vertical face too, and gives each piece the key (1, 0) when its sample is in `marked` ({(sx, sz)} or {(sx, sz): the building's lowest height there}: then only the part of a piece over that height gets (1, 0), the part under it (0, 0)), (0, 0) otherwise. A triangle that touches no marked sample is not cut:
    it stays whole."""
    sub = world_fit.SUB

    def pieces(corners):
        whole = [((0, 0), [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)])] if _area3(corners) > EPS else []
        xs, zs = [c[0] for c in corners], [c[2] for c in corners]
        ranges = (range(math.floor((min(xs) + 0.5) * sub), math.floor((max(xs) + 0.5) * sub) + 1), range(math.floor((min(zs) + 0.5) * sub), math.floor((max(zs) + 0.5) * sub) + 1))
        if not any((sx, sz) in marked for sx in ranges[0] for sz in ranges[1]):
            return whole
        first = tuple((c[0], c[2], w) for c, w in zip(corners, ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0))))
        out = []
        for sx in ranges[0]:
            for sz in ranges[1]:
                poly = tile_clip._clip_polygon(first, ((0, sx / sub - 0.5, True), (0, (sx + 1) / sub - 0.5, False), (1, sz / sub - 0.5, True), (1, (sz + 1) / sub - 0.5, False)))
                if len(poly) < 3:
                    continue
                ws = [p[2] for p in poly]
                pts = [tuple(sum(w[q] * corners[q][a] for q in range(3)) for a in range(3)) for w in ws]
                if sum(_area3((pts[0], pts[k], pts[k + 1])) for k in range(1, len(pts) - 1)) <= EPS:
                    continue
                mx, mz = sum(p[0] for p in pts) / len(pts), sum(p[2] for p in pts) / len(pts)
                if (math.floor((mx + 0.5) * sub), math.floor((mz + 0.5) * sub)) != (sx, sz):
                    continue      # a piece lying on a line between two samples belongs to the one its middle is in
                if (sx, sz) not in marked:
                    out.append(((0, 0), ws))
                    continue
                low = marked[(sx, sz)] if isinstance(marked, dict) else None
                if low is None:
                    out.append(((1, 0), ws))
                    continue
                # the building's lowest point over this sample: the rock is cut only above it (under an eave the rock stays up to the eave's underside)
                for key, part in ((((0, 0)), _clip_height(ws, [c[1] for c in corners], low, below=True)), ((1, 0), _clip_height(ws, [c[1] for c in corners], low, below=False))):
                    if len(part) >= 3 and sum(_area3(tuple(tuple(sum(w[q] * corners[q][a] for q in range(3)) for a in range(3)) for w in (part[0], part[k], part[k + 1]))) for k in range(1, len(part) - 1)) > EPS:
                        out.append((key, part))
        return out
    return pieces


def _clip_height(ws, ys, low, below):
    """The polygon `ws` (barycentric weights over a triangle whose corner heights are `ys`) cut to the part at or under `low` (below) or over it."""
    f = [sum(w[q] * ys[q] for q in range(3)) - low for w in ws]
    out = []
    for k in range(len(ws)):
        a, b, fa, fb = ws[k], ws[(k + 1) % len(ws)], f[k], f[(k + 1) % len(ws)]
        ina, inb = (fa <= 0) if below else (fa > 0), (fb <= 0) if below else (fb > 0)
        if ina:
            out.append(a)
        if ina != inb:
            t = fa / (fa - fb)
            out.append(tuple(a[q] + (b[q] - a[q]) * t for q in range(3)))
    return out


def cut_samples(path, marked, which):
    """The parts of the primitives `which(own material name)` accepts that lie over a marked sample ({(sx, sz)}, world_fit.SUB to a cell) are cut away, the rest kept; returns the
    number of triangles cut or dropped. A made rock's face under a building's own plan lies inside the building."""
    return to_run(path, lambda a, b: a == 1, lambda x, z: 0.0, which, pieces=outside_samples(marked))
