"""A walked cell of a room whose middle lies in Let's Go's collision AND where play's camera shows nothing of the player is shut: Let's Go
lets nobody stand at its middle, and RED standing there is gone behind the wall. The camera is the game's (dress.json `views`, which a test
of the game's holds to its constants). A cell a door, a spot or a layer names, or one a way needs, stays.

So is one over whose middle a drawn thing lies at the body's height, though the camera still sees him: the foot of a bed, a counter or a
kitchen drawn into the cell would stand round his legs (BUG-5e1a7c77)."""
import json
import math
from pathlib import Path

import numpy as np

import stood
import unseen

# over the floor: what a line is drawn from to the eye (his middle, the point looked at, his cap); sight.py reads these names
LOW, MIDDLE_LINE, TOP = json.loads((Path(__file__).parent / 'dress.json').read_text(encoding='utf-8'))['views']['lines']
UNDRAWN = ('water', 'light', 'shadow', 'effect', 'mist')
BODY = 0.2      # half a body's width: a thing drawn this near a cell's middle stands in whoever stands there
STEPPED = 0.15      # what lies no higher over the floor than this is walked on: a carpet, a plate, a sill


def _kept(polygon, height, over):
    """The part of the polygon over (over=1) or under (-1) `height`."""
    out = []
    for n, p in enumerate(polygon):
        q = polygon[(n + 1) % len(polygon)]
        a, b = over * (p[1] - height), over * (q[1] - height)
        if a >= 0:
            out.append(p)
        if a * b < 0:
            out.append(p + (q - p) * (a / (a - b)))
    return out


def _off(polygon, x, z):
    """How far (x, z) lies from the flat polygon: 0 inside it. A face seen edge on is a line."""
    sides, least = [], math.inf
    for n, (ax, az) in enumerate(polygon):
        bx, bz = polygon[(n + 1) % len(polygon)]
        dx, dz = bx - ax, bz - az
        long = dx * dx + dz * dz
        along = max(0.0, min(1.0, ((x - ax) * dx + (z - az) * dz) / long)) if long else 0.0
        least = min(least, math.hypot(x - ax - along * dx, z - az - along * dz))
        sides.append(dx * (z - az) - dz * (x - ax))
    area = sum(polygon[n][0] * polygon[(n + 1) % len(polygon)][1] - polygon[(n + 1) % len(polygon)][0] * polygon[n][1] for n in range(len(polygon)))
    inside = abs(area) > 1e-9 and (all(s >= 0 for s in sides) or all(s <= 0 for s in sides))
    return 0.0 if inside else least


def view_of(views, place):
    """(pitch radians, boom, measured) of the FireRed place `place`, a room."""
    for key, (pitch, boom) in views['places'].items():
        if key == place or key.endswith('_') and place.startswith(key):
            return math.radians(pitch), boom, True
    kind = ('house' if place in ('home', 'rival_home', 'bedroom') or '_house' in place else 'lab' if place == 'lab'
            else 'center' if place.endswith('_center') else 'gym' if place.endswith('_gym') else 'room')
    pitch, boom = views[kind]
    return math.radians(pitch), boom, kind != 'room'


def boxed(cameras, x, z):
    """The view of the smallest of the zone's own cameras that holds (x, z), or None."""
    best = None
    for c in cameras:
        a = c['box']
        if a[0] <= x <= a[2] and a[1] <= z <= a[3]:
            size = (a[2] - a[0]) * (a[3] - a[1])
            if best is None or size < best[0]:
                ex, ey, ez = c['eye']
                ey, ez = ey - c['look'][0], ez - c['look'][1]
                best = (size, (math.atan2(ey, math.hypot(ex, ez)), math.sqrt(ex * ex + ey * ey + ez * ez), True))
    return best and best[1]


class Room:
    def __init__(self, zone, triangles, target):
        t = np.asarray(triangles, float)
        self.zone, self.target = zone, target
        self.a, self.e1, self.e2 = t[:, 0], t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
        self.x0, self.x1, self.z1 = t[:, :, 0].min(1), t[:, :, 0].max(1), t[:, :, 2].max(1)
        self.y0, self.y1, self.z0 = t[:, :, 1].min(1), t[:, :, 1].max(1), t[:, :, 2].min(1)
        self.near = {}

    def stands_in(self, cell):
        """Whether a face lies within BODY of the cell's middle somewhere between the floor it walks on and the top of a body."""
        x, z = cell
        heights = self.zone.get('heights')
        floor = heights[z][x] / 100 if heights else 0.0
        low, high, cx, cz = floor + STEPPED, floor + TOP, x + 0.5, z + 0.5
        near = ((self.x0 <= cx + BODY) & (self.x1 >= cx - BODY) & (self.z0 <= cz + BODY) & (self.z1 >= cz - BODY)
                & (self.y0 < high) & (self.y1 > low))
        for k in np.nonzero(near)[0]:
            face = [self.a[k], self.a[k] + self.e1[k], self.a[k] + self.e2[k]]
            face = _kept(_kept(face, low, 1), high, -1)
            if face and _off([(p[0], p[2]) for p in face], cx, cz) <= BODY:
                return True
        return False

    def covered(self, cell, pitch, boom, up):
        """Whether the line from `up` over the cell's floor to the eye goes through a face."""
        x, z = cell
        heights = self.zone.get('heights')
        feet = np.array([x + 0.5, heights[z][x] / 100 if heights else 0.0, z + 0.5])
        if cell not in self.near:
            self.near[cell] = np.nonzero((self.x0 <= x + 0.5) & (self.x1 >= x + 0.5) & (self.z1 >= z))[0]
        body = feet + (0, up, 0)
        eye = feet + (0, self.target + boom * math.sin(pitch), boom * math.cos(pitch))
        d = eye - body
        k = self.near[cell]      # and of those only the ones whose box the line itself reaches
        k = k[(self.z0[k] <= eye[2]) & (self.z1[k] >= body[2]) & (self.y0[k] <= max(body[1], eye[1])) & (self.y1[k] >= min(body[1], eye[1]))]
        a, e1, e2 = self.a[k], self.e1[k], self.e2[k]
        p = np.cross(d, e2)
        det = (e1 * p).sum(1)
        ok = np.abs(det) > 1e-9
        inv = np.where(ok, 1 / np.where(ok, det, 1), 0)
        s = body - a
        u = (s * p).sum(1) * inv
        q = np.cross(s, e1)
        v = (q @ d) * inv
        along = (e2 * q).sum(1) * inv
        return bool((ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (along > 0.02) & (along < 1)).any())


def pitch_of(room, walked, view, views):
    """The angle of an unmeasured room, raised as the game raises it (presentation.rs room_pitch)."""
    pitch, boom, measured = view
    if measured:
        return pitch
    most = max(math.radians(views['room_pitch_most']), pitch)
    steps = int(math.ceil(math.degrees(most - pitch)))
    at = lambda s: min(pitch + math.radians(s), most)
    free = [c for c in walked if not boxed(room.zone.get('cameras', []), c[0] + .5, c[1] + .5)]
    step = 0
    while True:
        before = step
        for c in free:
            if room.covered(c, at(step), boom, LOW):
                step = next((s for s in range(step + 1, steps + 1) if not room.covered(c, at(s), boom, LOW)), step)
        if step == before or step == steps:
            return at(step)


def _faced(layers, walked):
    """[{the cells a sign, a thing or an act of the layers is faced from}]; a warp and a trigger are stood on. A person nobody walks beside
    stands behind a counter: he is talked to from two cells off (BUG-5e1a7b85's reach red: CELADON RESTAURANT's cook)."""
    out = []
    for layer in layers:
        on = [(k, c, None) for k, c in layer.get('cells', {}).items() if not k.startswith(('warp:', 'trigger:'))]
        for name, (x, z), behavior in on + [('', a['cell'], a.get('behavior')) for a in layer.get('acts', [])]:
            sides = {(x, z + 1)} if behavior in stood.NORTH else {(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)}
            if name.startswith('npc:') and not sides & walked:
                sides = {(x + 2, z), (x - 2, z), (x, z + 2), (x, z - 2)}
            out.append(sides)
    return out


def cells(zone, layers, drawn, views):
    """The cell rows of `zone` with those cells shut, and the cells. `drawn`: [(material, (n, 3, 3) triangles in the zone's cells)];
    `views`: dress.json's `views`; the zone's `middle_shut`: its walked cells whose middle Let's Go's collision holds."""
    rows = [list(row) for row in zone['cells']]
    walked = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == '.'}
    asked = sorted(walked & {tuple(c) for c in zone.get('middle_shut', [])})
    triangles = [t for name, t in drawn if len(t) and not any(w in name.lower() for w in UNDRAWN)]
    if not asked or not triangles:
        return zone['cells'], []
    room = Room(zone, np.concatenate(triangles), views['target'])
    view = view_of(views, layers[0].get('firered', ''))
    pitch = pitch_of(room, sorted(walked), view, views)
    named = unseen.held(layers, zone) | {tuple(s['cell']) for s in zone.get('spots', [])}
    faced = _faced(layers, walked)      # what A is pressed on keeps a cell to press it from: the layers are written already (R15)
    # a person is walked round, so no way past one may be shut either; a tree to cut or a boulder (`things`) goes and is walked through
    people = {tuple(c) for layer in layers for k, c in layer.get('cells', {}).items() if k.startswith('npc:') and k not in layer.get('things', [])}
    # and what a layer opens, lands on or gates is walked too: a way through one of them counts as a way
    opened = {tuple(c) for layer in layers for key in ('open', 'land') for c in layer.get(key, [])}
    opened |= {tuple(c) for layer in layers for gate in layer.get('gates', []) for c in gate['cells']}
    barred = {tuple(b['cell']) for layer in layers for b in layer.get('blocked', [])} - opened      # a layer's own wall is no way
    shut = []
    for x, z in asked:
        own = boxed(zone.get('cameras', []), x + .5, z + .5) or (pitch, view[1])
        if (x, z) in named or not (room.stands_in((x, z)) or all(room.covered((x, z), own[0], own[1], up) for up in (LOW, MIDDLE_LINE, TOP))):
            continue
        if any((x, z) in sides and not sides & (walked - {(x, z)}) for sides in faced):
            continue
        if any(stood._pieces(on - {(x, z)}) > stood._pieces(on) for on in ((walked | opened) - barred, (walked | opened) - barred - people)):
            continue
        walked.discard((x, z))
        rows[z][x] = '#'
        shut.append((x, z))
    return [''.join(r) for r in rows], shut
