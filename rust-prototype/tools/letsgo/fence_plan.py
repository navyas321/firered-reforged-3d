"""fences-one-rule (design reports/design-fences-1222.md, D-1347): every outdoor fence by one rule, per run of FireRed's fence cells, never per cell.

This module is the plan alone: which cells are fence (rule a), the runs they make (b), whether a run keeps the model's fence or is made anew whole (c), the
model pieces that go (c, d), and a made run's posts and spans on the drawn ground (e, f). It reads no file and moves no triangle: the importer calls it once
per map and lays the donor along what it answers.

Cells are centred on whole numbers (cell (x, z) spans x - 0.5 .. x + 0.5). A piece is a joined piece of the model's fence: {'id', 'box': (x0, x1, z0, z1)}."""
import math

import area_rules

POST = 0.2                          # a post's width: a run ends half a post inside its end cells
NEAR = 1.0                          # a model piece lies along a run within this across it
SERVED = 0.75                       # a cell is served when the run's rails lie over this much of its length
ROW = 0.25                          # one sample row of a cell
STRETCH = (0.66, 1.5)               # how far a donor's span may be stretched along (scenery_fit's spans)
_SAMPLES = (-0.375, -0.125, 0.125, 0.375)


def fence_cells(fm):
    """Rule a: FireRed's tile alone. The blocked cells it draws a fence on."""
    # BUG-023393bd: FireRed's brown posts are fence cells too, though the fill does not call them one: where no donor serves them the made posts still stand.
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, c in enumerate(row)
            if c == 'X' and (area_rules.fill_kind(fm, x, z) == 'fence' or area_rules.line_kind(fm, x, z) in area_rules.POSTS and area_rules.fill_kind(fm, x, z) == 'rock')}


def runs(cells):
    """Rule b: rows first (two cells or more), then the columns of the cells no row holds, a column's end joined to the row cell beside it (a corner or a T
    shares one post); a cell left alone is a run of one, along x. [{'axis': 0 (along x) or 1 (along z), 'cells': [...] in order}], in a fixed order."""
    cells = set(cells)
    out, in_row = [], set()
    for x, z in sorted(cells, key=lambda c: (c[1], c[0])):
        if (x - 1, z) in cells or (x + 1, z) not in cells:
            continue
        row = [(x, z)]
        while (row[-1][0] + 1, z) in cells:
            row.append((row[-1][0] + 1, z))
        in_row.update(row)
        out.append(dict(axis=0, cells=row))
    for x, z in sorted(cells - in_row):
        if (x, z - 1) in cells - in_row:
            continue
        col = [(x, z)]
        while (x, col[-1][1] + 1) in cells - in_row:
            col.append((x, col[-1][1] + 1))
        head, tail = (x, col[0][1] - 1), (x, col[-1][1] + 1)
        joined = ([head] if head in in_row else []) + col + ([tail] if tail in in_row else [])
        out.append(dict(axis=1 if len(joined) > 1 else 0, cells=joined))
    return out


def _span_of(box, axis):
    return (box[0], box[1]) if axis == 0 else (box[2], box[3])


def _across(box, axis):
    return (box[2], box[3]) if axis == 0 else (box[0], box[1])


def is_rail(piece):
    x0, x1, z0, z1 = piece['box']
    return max(x1 - x0, z1 - z0) >= area_rules.FENCE_RAIL_MIN


def assign(found, pieces):
    """Rule c: each piece to the run it lies along (its middle within NEAR across, overlapping along): the nearest across, then the longest overlap, else none.
    {run number: [piece]}, [pieces of no run]."""
    by, loose = {i: [] for i in range(len(found))}, []
    for p in pieces:
        best = None
        for i, r in enumerate(found):
            a = r['axis']
            line = r['cells'][0][1 - a]
            lo, hi = r['cells'][0][a] - 0.5, r['cells'][-1][a] + 0.5
            s0, s1 = _span_of(p['box'], a)
            x0, x1, z0, z1 = p['box']
            long_axis = 0 if x1 - x0 >= z1 - z0 else 1
            if is_rail(p) and long_axis != a:
                continue
            across = abs(sum(_across(p['box'], a)) / 2 - line)
            over = min(s1, hi) - max(s0, lo)
            if across <= NEAR and over > 0 and (best is None or (across, -over) < best[0]):
                best = ((across, -over), i)
        (loose if best is None else by[best[1]]).append(p)
    return by, loose


def _covered(intervals, lo, hi):
    """The length of [lo, hi] the intervals lie over."""
    total, end = 0.0, lo
    for a, b in sorted(intervals):
        a, b = max(a, end), min(b, hi)
        if b > a:
            total += b - a
            end = b
    return total


def served(run, pieces, cell):
    a = run['axis']
    c = cell[a]
    return _covered([_span_of(p['box'], a) for p in pieces if is_rail(p)], c - 0.5, c + 0.5) >= SERVED - 1e-9


def samples_on(box, cell):
    """The sample points of a cell (4 x 4) a piece's box holds; a piece thinner than a sample is taken at its middle line."""
    x0, x1, z0, z1 = box
    if x1 - x0 < ROW:
        x0, x1 = (x0 + x1 - ROW) / 2, (x0 + x1 + ROW) / 2
    if z1 - z0 < ROW:
        z0, z1 = (z0 + z1 - ROW) / 2, (z0 + z1 + ROW) / 2
    return {(i, j) for i, dx in enumerate(_SAMPLES) for j, dz in enumerate(_SAMPLES) if x0 <= cell[0] + dx <= x1 and z0 <= cell[1] + dz <= z1}


def _cells_under(box):
    x0, x1, z0, z1 = box
    return [(x, z) for x in range(math.floor(x0 + 0.5), math.floor(x1 + 0.5) + 1) for z in range(math.floor(z0 + 0.5), math.floor(z1 + 0.5) + 1)]


def over_walked(fm, run, piece):
    """Rule c's bar on a model's fence: more than one sample row of a walked cell lies under the piece, across the run; or it runs on past the run's end into a
    walked cell (a gate) by more than a sample."""
    a = run['axis']
    on_line = run['cells'][0][1 - a]
    for c in _cells_under(piece['box']):
        if not area_rules.walkable(fm, *c):
            continue
        got = samples_on(piece['box'], c)
        if len({s[1 - a] for s in got}) > 1:
            return True
        if c[1 - a] == on_line and len({s[a] for s in got}) > 1:
            return True
    return False


def line_points(run, faces):
    """The line of a made run: through the cell middles, ending half a post inside its end cells (a joined end stays at its cell's middle: one post there).
    `faces[cell]` (rule f): where another thing fills the line in a cell, the across coordinate of its face inside the cell, so the fence goes along it; None:
    the cell has no free ground and the line breaks there. [[(x, z), ...], ...]: one polyline per unbroken part."""
    a, cells = run['axis'], run['cells']
    half = 0.5 - POST / 2
    parts, part = [], []
    for k, c in enumerate(cells):
        if c in faces and faces[c] is None:
            if part:
                parts.append(part)
            part = []
            continue
        across = faces.get(c, c[1 - a])
        lo, hi = c[a] - 0.5, c[a] + 0.5
        meets = c in run.get('joined', ()) or c in run.get('corner', ())      # this end stops at the cell's middle: a post the two runs share
        lo = c[a] - half if not part and not (k == 0 and meets) else lo
        hi = c[a] + half if (k == len(cells) - 1 or faces.get(cells[k + 1], 0) is None) and not meets else hi
        if meets:
            if k == 0:
                lo = c[a]
            else:
                hi = c[a]
        pt = (lambda v: (v, across)) if a == 0 else (lambda v: (across, v))
        if part and part[-1][1 - a] != across:
            part.append(pt(lo))      # the line steps aside (or back) at the cells' common side
        if not part:
            part.append(pt(lo))
        part.append(pt(hi))
    if part:
        parts.append(part)
    return [_straight(p) for p in parts]


def _straight(points):
    """The points where the line turns, and its two ends."""
    out = []
    for p in points:
        if out and out[-1] == p:
            continue
        if len(out) > 1 and ((out[-2][0] == out[-1][0] == p[0]) or (out[-2][1] == out[-1][1] == p[1])):
            out[-1] = p
        else:
            out.append(p)
    return out


def posts_and_spans(points, span_len, ground):
    """Rules c and e: a post at both ends and at every turn, and between two of them as many equal spans as keep the donor's span stretched within STRETCH;
    every post on the drawn ground under its foot. ([(x, y, z)], [(from post number, to post number, stretch)])."""
    posts, spans = [], []

    def post(x, z):
        posts.append((x, ground(x, z), z))
        return len(posts) - 1
    last = post(*points[0])
    for (x0, z0), (x1, z1) in zip(points, points[1:]):
        length = math.hypot(x1 - x0, z1 - z0)
        n = max(1, round(length / span_len))
        if length / n / span_len > STRETCH[1]:
            n += 1
        while n > 1 and length / n / span_len < STRETCH[0]:
            n -= 1
        for k in range(1, n + 1):
            here = post(x0 + (x1 - x0) * k / n, z0 + (z1 - z0) * k / n)
            spans.append((last, here, length / n / span_len))
            last = here
    return posts, spans


def relay(run, span_len, ground):
    """A made run's posts and spans along its `lines` for a donor whose own span is `span_len` long (the limits of STRETCH are the donor's, not 1.0's)."""
    posts, spans = [], []
    for part in run['lines']:
        p, s = posts_and_spans(part, span_len, ground)
        spans += [(a + len(posts), b + len(posts), k) for a, b, k in s]
        posts += p
    return dict(run, posts=posts, spans=spans)


def fence_plan(fm, pieces, ground, faces=None, span_len=1.0, cells=None):
    """The one rule, once per map. Returns dict(
    cells={cell: 'model' | 'made' | 'none'}, runs=[{axis, cells, source, posts, spans}], taken={piece ids that go}, log=[lines])."""
    faces = faces or {}
    cells = fence_cells(fm) if cells is None else set(cells)
    found = runs(cells)
    row_cells = {c for r in found if r['axis'] == 0 and len(r['cells']) > 1 for c in r['cells']}
    for r in found:
        if r['axis'] == 1:
            r['joined'] = [c for c in r['cells'] if c in row_cells]
    by, loose = assign(found, pieces)
    out = dict(cells={}, runs=[], taken=set(), log=[])

    def kept(i, r):      # the model's own pieces serve the run whole
        own = [c for c in r['cells'] if c not in r.get('joined', ())]
        return bool(by[i]) and all(served(r, by[i], c) for c in own) and not any(over_walked(fm, r, p) for p in by[i])
    # A row a made column meets at its end cell ends at that cell's middle, on the corner's one post: no rail runs on past it.
    met = {c for i, r in enumerate(found) if r['axis'] == 1 and not kept(i, r) for c in r['joined']}
    for r in found:
        if r['axis'] == 0 and len(r['cells']) > 1:
            r['corner'] = [c for c in (r['cells'][0], r['cells'][-1]) if c in met]
    for i, r in enumerate(found):
        mine = by[i]
        own = [c for c in r['cells'] if c not in r.get('joined', ())]
        if kept(i, r):
            out['runs'].append(dict(axis=r['axis'], cells=r['cells'], source='model', posts=[], spans=[]))
            for c in own:
                out['cells'][c] = 'model'
            continue
        out['taken'] |= {p['id'] for p in mine}
        made = relay(dict(axis=r['axis'], cells=r['cells'], source='made', lines=line_points(r, faces)), span_len, ground)
        out['runs'].append(made)
        for c in own:
            if c in faces and faces[c] is None:
                out['cells'][c] = 'none'
                out['log'].append(f'fence cell {c}: another thing fills it, no free ground: no fence there')
            else:
                out['cells'][c] = 'made'
    for p in loose:      # rule d: the model's fence FireRed has no run for stays as scenery, never on a walked cell
        if any(area_rules.walkable(fm, *c) and samples_on(p['box'], c) for c in _cells_under(p['box'])):
            out['taken'].add(p['id'])
    return out


def lay(run, donor):
    """Rules c and e: a made run's triangles from ONE donor. donor = dict(post=[triangles about the post's foot at (0, 0, 0)], span=[triangles from x = 0 to
    x = length along +x, on y = 0, their middle line at z = 0], length). Posts are laid unscaled, one on each planned post; a span is stretched along only, turned
    onto its line, and runs from the one post's foot height to the other's. A triangle is three (x, y, z)."""
    out = []
    for x, y, z in run['posts']:
        out += [tuple((px + x, py + y, pz + z) for px, py, pz in tri) for tri in donor['post']]
    for a, b, _ in run['spans']:
        (x0, y0, z0), (x1, y1, z1) = run['posts'][a], run['posts'][b]
        length = math.hypot(x1 - x0, z1 - z0)
        ux, uz = (x1 - x0) / length, (z1 - z0) / length
        for tri in donor['span']:
            laid = []
            for px, py, pz in tri:
                t = px / donor['length']
                laid.append((x0 + ux * t * length - uz * pz, y0 + (y1 - y0) * t + py, z0 + uz * t * length + ux * pz))
            out.append(tuple(laid))
    return out


def faces(found, solids):
    """Rule f: {cell: across coordinate, or None} for the fence cells where another thing (a rock, a cliff, a building: `solids`, the plan boxes of what stands
    higher than the fence) fills the run's line. The fence goes along the thing's face inside its own cell, on the side nearest the line; None where the cell has
    no free ground."""
    out = {}
    half = POST / 2
    for r in found:
        a = r['axis']
        for c in r['cells']:
            if c in r.get('joined', ()):
                continue
            line = c[1 - a]
            taken = sorted(_across(b, a) for b in solids
                           if min(_span_of(b, a)[1], c[a] + 0.5) - max(_span_of(b, a)[0], c[a] - 0.5) > ROW)
            holds = lambda v: any(lo < v + half - 1e-9 and hi > v - half + 1e-9 for lo, hi in taken)
            if not holds(line):
                continue
            free = [v for lo, hi in taken for v in (lo - half, hi + half) if line - 0.5 + half <= v <= line + 0.5 - half and not holds(v)]
            out[c] = round(min(free, key=lambda v: abs(v - line)), 3) if free else None
    return out


def _between(tri, lo, hi):
    """The part of a triangle with x in [lo, hi], as triangles."""
    poly = list(tri)
    for sign, edge in ((1, lo), (-1, -hi)):
        cut = []
        for p, q in zip(poly, poly[1:] + poly[:1]):
            dp, dq = sign * p[0] - edge, sign * q[0] - edge
            if dp >= 0:
                cut.append(p)
            if dp * dq < 0:
                k = dp / (dp - dq)
                cut.append(tuple(u + (v - u) * k for u, v in zip(p, q)))
        poly = cut
        if not poly:
            return []
    return [(poly[0], poly[i], poly[i + 1]) for i in range(1, len(poly) - 1)]


def donor_parts(tris, post_max=area_rules.FENCE_RAIL_MIN):
    """Which of a whole fence's triangles (((x, y, z) x3)) are what: dict(axis: 0 or 2, the run's; post: the first post's triangle numbers, or None for a
    fence with no two posts; rails; start, across: the first post's middle (the panel's end and middle without posts); length: post to post)."""
    xs, zs = [v[0] for t in tris for v in t], [v[2] for t in tris for v in t]
    a = 0 if max(xs) - min(xs) >= max(zs) - min(zs) else 2
    b = 2 - a
    parent = list(range(len(tris)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    seen = {}
    for i, t in enumerate(tris):
        for v in t:
            j = seen.setdefault(tuple(round(c, 3) for c in v), i)
            parent[find(i)] = find(j)
    groups = {}
    for i in range(len(tris)):
        groups.setdefault(find(i), []).append(i)
    ext = lambda g, k: (min(v[k] for i in g for v in tris[i]), max(v[k] for i in g for v in tris[i]))
    size = lambda g: ext(g, a)[1] - ext(g, a)[0]
    mid = lambda g, k: sum(ext(g, k)) / 2
    every = range(len(tris))
    height = ext(every, 1)[1] - ext(every, 1)[0]
    short = [g for g in groups.values() if size(g) < post_max]
    rails = sorted(i for g in groups.values() if size(g) >= post_max for i in g)      # (cut at the post middles by whoever lays them)
    # a post is told by its height (a cap, a knot or a picket is short too but low), and two posts count only when they stand a post's distance apart along the run
    tall = sorted((g for g in short if ext(g, 1)[1] - ext(g, 1)[0] >= height / 2), key=lambda g: ext(g, a)[0])
    second = next((g for g in tall[1:] if mid(g, a) - mid(tall[0], a) >= post_max), None)
    if second is None:
        return dict(axis=a, post=None, rails=list(every), start=ext(every, a)[0], across=mid(every, b), length=max(size(every), post_max))
    first = tall[0]
    post = sorted(i for g in short if abs(mid(g, a) - mid(first, a)) < post_max / 2 and abs(mid(g, b) - mid(first, b)) < post_max / 2 for i in g)      # its cap with it
    return dict(axis=a, post=post, rails=rails, start=mid(first, a), across=mid(first, b), length=mid(second, a) - mid(first, a))


def donor_from(tris, post_max=area_rules.FENCE_RAIL_MIN):
    """Rule c: one donor out of a whole fence's triangles (((x, y, z) x3), standing on y = 0): {post, span, length} as `lay` takes them. The posts are the
    vertex-joined groups shorter than a rail; the span is every rail triangle between the middles of the first two posts, turned along +x. A fence with no posts
    of its own (a one-mesh panel, a flat card) is one span with no post: it is used whole."""
    d = donor_parts(tris, post_max)
    a, b = d['axis'], 2 - d['axis']
    turned = lambda t: tuple((v[a] - d['start'], v[1], (v[b] - d['across']) * (-1 if a == 2 else 1)) for v in t)
    if d['post'] is None:
        return dict(post=[], span=[turned(t) for t in tris], length=d['length'])
    span = [piece for i in d['rails'] for piece in _between(turned(tris[i]), 0.0, d['length'])]      # cut at the posts' middles, where the cut is hidden
    return dict(post=[turned(tris[i]) for i in d['post']], span=span, length=d['length'])

def placements(run, length):
    """A made run as glb_merge points: (the donor post's, the donor span's). The post stands unscaled on each planned post; the span (along +x from its post, `length`
    long) is stretched along, then tipped to the next post's foot height and turned onto its line: (x, y, z, (stretch, 1, 1), quaternion)."""
    if not length >= area_rules.FENCE_RAIL_MIN - 1e-9:
        raise ValueError(f'fence donor span {length!r} long: a span is at least {area_rules.FENCE_RAIL_MIN} (the run at {run.get("cells")})')
    posts = [(x, y, z) for x, y, z in run['posts']]
    spans = []
    for a, b, _ in run['spans']:
        (x0, y0, z0), (x1, y1, z1) = run['posts'][a], run['posts'][b]
        flat, rise = math.hypot(x1 - x0, z1 - z0), y1 - y0
        yaw, pitch = math.atan2(-(z1 - z0), x1 - x0), math.atan2(rise, flat)
        cy, sy, cp, sp = math.cos(yaw / 2), math.sin(yaw / 2), math.cos(pitch / 2), math.sin(pitch / 2)
        spans.append((x0, y0, z0, (math.hypot(flat, rise) / length, 1.0, 1.0), (sy * sp, sy * cp, cy * sp, cy * cp)))      # about y after about z
    return posts, spans


def model_pieces(tris):
    """Rule c: the model's fence as the plan reads it, from its triangles (((x, y, z) x3)): [{'id', 'box', 'tris'}], the joined pieces seen from above."""
    flat = [tuple((v[0], v[2]) for v in t) for t in tris]
    piece_of, boxes = area_rules.fence_pieces(flat)
    mine = {}
    for t, k in zip(tris, piece_of):
        mine.setdefault(k, []).append(t)
    return [dict(id=k, box=boxes[k], tris=mine[k]) for k in sorted(boxes)]
