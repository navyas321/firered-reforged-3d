"""Cameras over the walk that Let's Go's higher ground and the houses we stood hide (BUG-5e1a7bf8, D-2069; report route23-box-design-1228).
FireRed walks RED where something south of him rises over play's view (riding.rs: out of doors 32 degrees down from 10.5 cells). Those cells
get a camera box, the means Let's Go's own zones carry (`cameras`).

One measure for all who ask: RED is SHOWN on a cell from an eye when every straight line from three upright lines on him (his middle and
0.22 to either side, from his waist and the bag's lower edge to the cap's top, at his back) to that eye crosses no triangle of what is drawn."""
import math

import numpy as np

# riding.rs: CAMERA_PITCH_OUT, CAMERA_BOOM_OUT, CAMERA_TARGET, CAMERA_FOV_MADE
PITCH, BOOM, TARGET, FOV = 32, 10.5, 1.15, 34.5
LINES = (-0.22, 0.0, 0.22)      # his hair's half width is 0.215 (red.glb), his cap's 0.176, his bag's 0.14
FROM = 0.64      # the Waist joint (0.637) and the bag's lower edge: all of the chest, the whole bag
IN_PART = 0.9      # the shoulders: only "shown in part"
TOP = 1.47      # riding.rs RED_LINES' highest
STEP = 0.03
BACK = 0.21      # his back, the bag, stands this far toward the eye of his cell's middle (red.glb, facing north)
STEEPEST = 70      # whole degrees; Let's Go's own boxes out of doors stand up to 73
UNDRAWN = ('grassdecoration', 'flower', 'tufts', 'encgrass', 'plane0', 'tree', '_sha', 'water', 'sea_', 'wave', 'light', 'shadow', 'effect',
           'mist')      # walked through or not solid to the eye (by the material's name)
# Tree crowns ('tree', '_sha') hide nothing here on purpose (D-2130): behind a crown is Let's Go's own look, no mend of this sum.


def drawn_of(parts):
    """The triangles (n, 3, 3) of [(material, triangles)] that hide."""
    kept = [t for name, t in parts if len(t) and not any(word in name.lower() for word in UNDRAWN)]
    return np.concatenate(kept).astype(float) if kept else np.zeros((0, 3, 3))


class Drawn:
    """What is drawn (triangles (n, 3, 3) in cells) with each triangle's box, so that a cell reads only those near its lines."""

    def __init__(self, triangles):
        self.t = np.array(triangles, float).reshape(-1, 3, 3)
        self.low, self.high = self.t.min(1), self.t.max(1)

    def near(self, x, y, z):
        """Those that could cross a line from RED standing at (x, y, z) to an eye south of him."""
        lo, hi = self.low, self.high
        keep = (lo[:, 0] <= x + 0.23) & (hi[:, 0] >= x - 0.23) & (hi[:, 2] >= z) & (lo[:, 2] <= z + BOOM) & (hi[:, 1] >= y + FROM)
        return self.t[keep]


def eye(pitch):
    """What riding.rs makes of a row [0, y, z] with look [TARGET, 0], from RED's feet."""
    p = math.radians(pitch)
    return np.array([0.0, TARGET + BOOM * math.sin(p), BOOM * math.cos(p)])


HEIGHTS = np.array([TOP - STEP * k for k in range(int((TOP - FROM) / STEP) + 1)] + [FROM])


def lowest_seen(near, feet, pitch):
    """The lowest height h over his `feet` such that every point from TOP down to h, on all three lines, is seen from the eye at `pitch`;
    None where even his cap is hidden. Read down to FROM and no lower. `near`: Drawn.near's triangles."""
    if not len(near):
        return FROM
    seen_from = np.array(feet, float) + eye(pitch)
    points = np.array([[feet[0] + side, feet[1] + h, feet[2] + BACK] for h in HEIGHTS for side in LINES])
    e1, e2 = near[:, 1] - near[:, 0], near[:, 2] - near[:, 0]
    d = seen_from - points      # (rays, 3)
    pv = np.cross(d[:, None, :], e2[None, :, :])
    det = (e1[None] * pv).sum(2)
    ok = np.abs(det) > 1e-12
    inv = np.where(ok, 1 / np.where(ok, det, 1), 0)
    tv = points[:, None, :] - near[None, :, 0]
    u = (tv * pv).sum(2) * inv
    qv = np.cross(tv, e1[None])
    v = (qv * d[:, None, :]).sum(2) * inv
    far = (qv * e2[None]).sum(2) * inv
    hit = (ok & (u >= -1e-9) & (v >= -1e-9) & (u + v <= 1 + 1e-9) & (far > 1e-4) & (far < 1)).any(1)
    blocked = hit.reshape(len(HEIGHTS), len(LINES)).any(1)
    if not blocked.any():
        return FROM
    first = int(np.argmax(blocked))
    return None if first == 0 else float(HEIGHTS[first - 1])


def shown(near, feet, pitch, bar=FROM):
    found = lowest_seen(near, feet, pitch)
    return found is not None and found <= bar + 1e-9


def asked(drawn, feet, first=PITCH + 1):
    """(the least whole degree from `first` to STEEPEST that shows him, FROM), or where none does (the least that shows him in part,
    IN_PART), or (None, None): no eye shows him."""
    near = drawn.near(*feet)
    seen = [(p, lowest_seen(near, feet, p)) for p in range(first, STEEPEST + 1)]
    for bar in (FROM, IN_PART):
        for p, found in seen:
            if found is not None and found <= bar + 1e-9:
                return p, bar
    return None, None


def feet_of(cell, heights):
    x, z = cell
    return x + 0.5, heights[z][x] / 100 if heights else 0.0, z + 0.5


def row(cells, pitch):
    """A camera row over the rectangle of `cells`."""
    p = math.radians(pitch)
    xs, zs = [c[0] for c in cells], [c[1] for c in cells]
    return {'box': [min(xs), min(zs), max(xs) + 1, max(zs) + 1], 'eye': [0.0, round(TARGET + BOOM * math.sin(p), 3), round(BOOM * math.cos(p), 3)],
            'look': [TARGET, 0.0], 'fov': FOV}


def pitch_of(box):
    return math.degrees(math.asin(max(-1.0, min(1.0, (box['eye'][1] - box['look'][0]) / math.hypot(box['eye'][1] - box['look'][0], box['eye'][2])))))


def holds(box, cell):
    x0, z0, x1, z1 = box['box']
    return x0 <= cell[0] + 0.5 <= x1 and z0 <= cell[1] + 0.5 <= z1


def taken(boxes_, cell):
    """The box the game takes for `cell` (riding.rs camera_in): the smallest that holds it; None where none does."""
    held = [b for b in boxes_ if holds(b, cell)]
    return min(held, key=lambda b: (b['box'][2] - b['box'][0]) * (b['box'][3] - b['box'][1])) if held else None


def boxes(asking):
    """One camera for each stretch of asking cells that touch (the steepest any of them asks, so it does not move under his feet)."""
    left, out = set(asking), []
    for first in sorted(asking, key=lambda c: (c[1], c[0])):
        if first not in left:
            continue
        left.discard(first)
        stretch, next_ = [first], [first]
        while next_:
            x, z = next_.pop()
            for near in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if near in left:
                    left.discard(near)
                    stretch.append(near)
                    next_.append(near)
        out.append(row(stretch, max(asking[c] for c in stretch)))
    return out


def led(box, walked):
    """`box` a cell larger to the north, west and east where a walked cell lies there: the game takes a box by the cell he is in and eases
    the eye from where it is, so the rise begins a cell before the ledge near the eye would reach him (BUG-5e1a7bf8, Route 23 (12,19)).
    The south side, towards the eye, is what hides him: none is added there."""
    x0, z0, x1, z1 = box['box']
    if any((x, z0 - 1) in walked for x in range(x0, x1)):
        z0 -= 1
    if any((x0 - 1, z) in walked for z in range(z0, z1)):
        x0 -= 1
    if any((x1, z) in walked for z in range(z0, z1)):
        x1 += 1
    return dict(box, box=[x0, z0, x1, z1])


def settle(drawn, asking, walked, heights, own=(), log=lambda line: None):
    """(camera rows, the cells no eye shows) for the walked cells `asking`, measured against `drawn` (triangles): each takes the least eye
    that shows it, touching ones one box; then every walked cell a box holds is proved against the box the game takes (Let's Go's `own`
    included), and one the box's eye does not show gets a box of its own."""
    drawn = drawn if isinstance(drawn, Drawn) else Drawn(drawn)
    wanted, unseen, part = {}, set(), set()
    for c in sorted(asking):
        pitch, bar = asked(drawn, feet_of(c, heights))
        if pitch is None:
            unseen.add(c)
            continue
        wanted[c] = pitch
        if bar != FROM:
            part.add(c)
    there = set(walked)
    out = [led(b, there) for b in boxes(wanted)]
    others = {}
    for c in sorted(walked):
        if c not in unseen:
            others[c] = wanted.get(c)
    for _ in range(3):
        split = []
        for c, pitch in others.items():
            box = taken(out + list(own), c)
            if box is None or box not in out or box['box'] == [c[0], c[1], c[0] + 1, c[1] + 1]:
                continue
            near = drawn.near(*feet_of(c, heights))
            bar = IN_PART if c in part else FROM
            if shown(near, feet_of(c, heights), pitch_of(box), bar):
                continue
            if pitch is None:
                pitch = asked(drawn, feet_of(c, heights), PITCH)[0]
            if pitch is None:
                unseen.add(c)
                continue
            split.append(row([c], pitch))
        if not split:
            break
        out += split
    if part:
        log('%d cells shown in part only: %s' % (len(part), sorted(part)))
    return out, unseen


def walked_of(cells):
    return [(x, z) for z, row_ in enumerate(cells) for x, c in enumerate(row_) if c == '.']


def hidden_at_play(drawn, cells, heights):
    """Those of `cells` play's own eye does not show."""
    drawn = drawn if isinstance(drawn, Drawn) else Drawn(drawn)
    return [c for c in cells if not shown(drawn.near(*feet_of(c, heights)), feet_of(c, heights), PITCH)]


def beside(drawn, held, walked, heights):
    """Those of the `walked` cells outside `held` (the cells some camera box holds) that play's eye shows less than half of and that the walk
    reaches from a box through such cells only, past a side or round a corner: Let's Go's box ends a row short of where FireRed walks
    (BUG-5e1a7bf8, Route 23 (19, 23); resort_gorgeous (43, 4))."""
    drawn = drawn if isinstance(drawn, Drawn) else Drawn(drawn)
    there, held = set(walked), set(held)
    found, next_ = set(), list(held)
    while next_:
        x, z = next_.pop()
        for c in ((x + i, z + k) for i in (-1, 0, 1) for k in (-1, 0, 1)):
            if c in there and c not in held and c not in found and not shown(drawn.near(*feet_of(c, heights)), feet_of(c, heights), PITCH, IN_PART):
                found.add(c)
                next_.append(c)
    return found


def of_houses(drawn, cells, heights):
    """The camera boxes over the walked cells of a place we made that the houses we stood there hide: `drawn`, their triangles as they
    stand (cells)."""
    if not len(drawn):
        return []
    drawn = Drawn(drawn)
    walked = walked_of(cells)
    return settle(drawn, hidden_at_play(drawn, walked, heights), walked, heights)[0]


def reached(drawn, cells, heights):
    """Those of the walked `cells` some eye up to the steepest shows RED on (D-2074), by the same measure as a box's eye."""
    if not len(drawn):
        return set(cells)
    drawn = Drawn(drawn)
    return {c for c in cells if asked(drawn, feet_of(c, heights), PITCH)[0] is not None}


def of_zone(flat, cells, heights, kind, own):
    """The camera boxes of an out-of-doors zone with rows `cells`, its level ground `flat` and Let's Go's own cameras `own` (their cells are theirs)."""
    if kind not in ('town', 'route') or not len(flat):
        return []
    drawn = Drawn(flat)
    walked = [c for c in walked_of(cells) if not any(holds(b, c) for b in own)]
    return settle(drawn, hidden_at_play(drawn, walked, heights), walked, heights, own)[0]
