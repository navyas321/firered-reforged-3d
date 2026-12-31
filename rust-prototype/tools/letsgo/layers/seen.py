"""Who a made room draws and a player standing at it cannot see (a creature nobody can see is as good as left out).

A player stands at it on the walked cells next to it (where there are none, on any walked cell). It is SEEN from a walked cell when the camera play uses on that cell (riding.rs `view_of`, a zone's own `cameras`
first) has at least SHARE of the points of its body's box inside the picture and no triangle of what is drawn between."""
import glob
import json
import math
import os

import numpy as np

from world import sightline, unseen

SHARE = 0.5
TARGET = 1.15                                   # riding.rs CAMERA_TARGET: the point looked at, over the player's feet
RED_MIDDLE = 0.6                                # riding.rs RED_LINES[0]
ROOM_PITCH_MOST = 55                            # presentation.rs: how steep a room's one angle may be, in degrees
BODY = {'person': (0.5, 1.45), 'creature': (0.6, 0.8)}      # width and height in cells: RED's size, and a low creature's
FOV = 34.5                                      # CAMERA_FOV_MADE, the picture's height in degrees
ASPECT = 16 / 9
FURNITURE_MOST = 1.5                            # world_zone.rs: the most a thing is lifted onto what stands in its cell
SHELF_MOST = 2.5                                # world_zone.rs: and a doll onto the shelf or locker south of its wall row


def view_of(place):
    """(pitch in degrees, boom in cells) of the made room of the FireRed map `place` (riding.rs `view_of`)."""
    if place.startswith(('silph_co_', 'rocket_hideout_')):
        return 48, 9
    if place.startswith('pokemon_mansion_'):
        return 50, 10
    named = {'cerulean_gym': (34.5, 11.4), 'vermilion_gym': (20, 6.9), 'ssanne_deck': (48, 13.7), 'ssanne_1f_corridor': (20, 6.9),
             'home': (26, 6), 'rival_home': (26, 6), 'bedroom': (26, 6), 'lab': (30, 6.3)}
    if place in named:
        return named[place]
    if '_house' in place:
        return 26, 6
    if place.endswith('_center'):
        return 15, 5.5
    if place.endswith('_gym'):
        return 30, 8.5
    return 26, 6


def room_pitch(triangles, walked, heights, place):
    """The angle the game looks down at in this room (presentation.rs `room_pitch`): its place's own, raised a degree at a time, to 55,
    until the line to RED's middle is clear from every cell he can stand on. A measured camera is not raised."""
    pitch, boom = view_of(place)
    if (pitch, boom) != (26, 6) or '_house' in place or place in ('home', 'rival_home', 'bedroom'):
        return pitch

    def seen_from(cell, degrees):
        feet = np.array(sightline.feet_of(cell, heights))
        p = math.radians(degrees)
        eye = feet + np.array([0.0, TARGET + boom * math.sin(p), boom * math.cos(p)])
        return blocked(eye, feet[None, :] + np.array([0.0, RED_MIDDLE, 0.0]), triangles)[0] < 0

    at, cells = pitch, sorted(walked)
    while True:
        before = at
        for cell in cells:
            if not seen_from(cell, at):
                at = next((s for s in range(at + 1, ROOM_PITCH_MOST + 1) if seen_from(cell, s)), at)
        if at in (before, ROOM_PITCH_MOST):
            return at


def eye_of(cell, heights, cameras, pitch, boom):
    """(eye, the point looked at) while the player stands on `cell`."""
    feet = np.array(sightline.feet_of(cell, heights))
    box = sightline.taken(cameras, cell)
    if box:
        return feet + np.array(box['eye']), feet + np.array([0.0, box['look'][0], box['look'][1]])
    p = math.radians(pitch)
    look = feet + np.array([0.0, TARGET, 0.0])
    return look + np.array([0.0, boom * math.sin(p), boom * math.cos(p)]), look


def body_points(feet, kind):
    wide, high = BODY[kind]
    x, y, z = feet
    return np.array([(x + wide * a, y + high * b, z) for a in (-0.45, -0.22, 0.0, 0.22, 0.45) for b in (0.1, 0.3, 0.5, 0.7, 0.9)])


def in_picture(eye, look, points):
    ahead = look - eye
    ahead = ahead / np.linalg.norm(ahead)
    right = np.cross(ahead, (0.0, 1.0, 0.0))
    right = right / np.linalg.norm(right)
    up = np.cross(right, ahead)
    d = points - eye
    depth = d @ ahead
    tall = math.tan(math.radians(FOV / 2))
    return (depth > 0.1) & (np.abs(d @ up) <= depth * tall) & (np.abs(d @ right) <= depth * tall * ASPECT)


def blocked(eye, points, triangles):
    """For each point, the index of a triangle between it and the eye, else -1."""
    out = np.full(len(points), -1)
    if not len(triangles):
        return out
    lo = np.minimum(points.min(0), eye) - 1e-3
    hi = np.maximum(points.max(0), eye) + 1e-3
    near = np.nonzero(((triangles.max(1) >= lo) & (triangles.min(1) <= hi)).all(1))[0]
    if not len(near):
        return out
    t = triangles[near]
    d = eye - points
    e1, e2 = t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
    pv = np.cross(d[:, None, :], e2[None, :, :])
    det = (e1[None] * pv).sum(2)
    ok = np.abs(det) > 1e-12
    inv = np.where(ok, 1 / np.where(ok, det, 1), 0)
    tv = points[:, None, :] - t[None, :, 0]
    u = (tv * pv).sum(2) * inv
    qv = np.cross(tv, e1[None])
    v = (qv * d[:, None, :]).sum(2) * inv
    far = (qv * e2[None]).sum(2) * inv
    hit = ok & (u >= -1e-9) & (v >= -1e-9) & (u + v <= 1 + 1e-9) & (far > 0.02) & (far < 1)
    found = hit.any(1)
    out[found] = near[hit[found].argmax(1)]
    return out


def drawn_at(triangles, x, z, low, high):
    """The height of the highest face drawn under (x, z) between `low` and `high`; `high` where no face at all is drawn under it."""
    a, b, c = triangles[:, 0], triangles[:, 1], triangles[:, 2]
    d = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
    flat = np.abs(d) < 1e-9
    d = np.where(flat, 1, d)
    u = ((b[:, 2] - c[:, 2]) * (x - c[:, 0]) + (c[:, 0] - b[:, 0]) * (z - c[:, 2])) / d
    v = ((c[:, 2] - a[:, 2]) * (x - c[:, 0]) + (a[:, 0] - c[:, 0]) * (z - c[:, 2])) / d
    inside = ~flat & (u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6)
    if not inside.any():
        return high
    y = (u * a[:, 1] + v * b[:, 1] + (1 - u - v) * c[:, 1])[inside]
    y = y[(y > low) & (y <= high + 0.01)]
    return float(y.max()) if len(y) else None


def rested(tops, cells, heights, cell, kind, doll, shown=None, triangles=None):
    """Where a thing that is no person is drawn: the layer's own `shown` point; else, on a shut made cell, the top of what stands
    there (a doll also of what stands south of it: world_zone.rs `rest_top`); else on the floor. A person stands on the floor."""
    x, z = cell
    floor = heights[z][x] / 100 if heights else 0.0
    if kind == 'person':
        return (x + 0.5, floor, z + 0.5)
    if shown:
        return tuple(shown)
    # (world_zone.rs `doll_top`: a doll on a walked cell too, and on what is drawn under the cell's middle, BUG-5e1a7c31)
    faces = doll and triangles is not None
    if faces or cells[z][x] == '#':
        for c, most in [((x, z), FURNITURE_MOST), ((x, z + 1), SHELF_MOST)][:2 if doll and cells[z][x] == '#' else 1]:
            for key in ('tops', 'solid'):
                top = next((row[2] / 100 for row in tops.get(key) or () if (row[0], row[1]) == c), None)
                if top is not None and top - floor <= most and faces:
                    top = drawn_at(triangles, c[0] + 0.5, c[1] + 0.5, floor + 0.05, top)
                if top is not None and top - floor <= most:
                    return (c[0] + 0.5, top, c[1] + 0.5)
    return (x + 0.5, floor, z + 0.5)


def seated(triangles, cell, floor):
    """Where one whom the layer seats is drawn (models.rs `seat_at`): over the middle of the seat under him, or a quarter cell beside
    where his point lies on the seat's back; None where no seat is there."""
    for east, south in ((0, 0), (0, 0.25), (0, -0.25), (0.25, 0), (-0.25, 0)):
        x, z = cell[0] + 0.5 + east, cell[1] + 0.5 + south
        a, b, c = triangles[:, 0], triangles[:, 1], triangles[:, 2]
        across = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
        flat = np.abs(across) < 1e-6
        across = np.where(flat, 1, across)
        u = ((b[:, 2] - c[:, 2]) * (x - c[:, 0]) + (c[:, 0] - b[:, 0]) * (z - c[:, 2])) / across
        v = ((c[:, 2] - a[:, 2]) * (x - c[:, 0]) + (a[:, 0] - c[:, 0]) * (z - c[:, 2])) / across
        high = u * a[:, 1] + v * b[:, 1] + (1 - u - v) * c[:, 1] - floor
        high = high[~flat & (u >= 0) & (v >= 0) & (u + v <= 1) & (high >= 0.2) & (high <= 0.65)]
        if not len(high):
            continue
        middle = triangles.mean(1)
        on = (np.abs(middle[:, 1] - floor - high.max()) <= 0.03) & (np.abs(middle[:, 0] - x) <= 0.5) & (np.abs(middle[:, 2] - z) <= 0.5)
        size = np.abs((b[:, 0] - a[:, 0]) * (c[:, 2] - a[:, 2]) - (b[:, 2] - a[:, 2]) * (c[:, 0] - a[:, 0])) * on
        if size.sum():
            x, z = (middle[:, 0] * size).sum() / size.sum(), (middle[:, 2] * size).sum() / size.sum()
        return (float(x), floor, float(z))
    return None


def hidden(people, walked, heights, triangles, names, place, cameras=()):
    """[(who, cell, the best share seen, the material most in the way)] of `people` [(who, cell, kind)] that no cell a player stands at it on sees."""
    boom, pitch = view_of(place)[1], room_pitch(triangles, walked, heights, place)
    out = []
    for who, cell, kind, *stand in people:
        x, z = cell
        floor = heights[z][x] / 100 if heights else 0.0
        points = body_points(stand[0] if stand else (x + 0.5, floor, z + 0.5), kind)
        best, before = -1.0, []
        beside = [c for c in walked if abs(c[0] - x) + abs(c[1] - z) == 1]
        for c in sorted(beside or walked, key=lambda c: (abs(c[0] - x) + abs(c[1] - z), c)):
            if c == tuple(cell):
                continue
            eye, look = eye_of(c, heights, cameras, pitch, boom)
            framed = in_picture(eye, look, points)
            if framed.mean() <= best:
                continue
            found = blocked(eye, points, triangles)
            share = float((framed & (found < 0)).mean())
            if share > best:
                best, before = share, [names[i] for i in found[found >= 0]]
            if best >= SHARE:
                break
        if best < SHARE:
            out.append((who, tuple(cell), round(max(best, 0.0), 2), max(set(before), key=before.count) if before else 'out of the picture'))
    return out


def drawn(world, zone):
    """(triangles (n, 3, 3), the material of each) of a made zone's model and pieces."""
    parts = []
    model = os.path.join(world, 'models', zone + '.glb')
    if os.path.isfile(model):
        parts += unseen.parts(model)
    listed = os.path.join(world, 'models', zone + '.json')
    if os.path.isfile(listed):
        with open(listed, encoding='utf-8') as f:
            for p in json.load(f).get('pieces', []):
                parts += [(m, unseen.stood(t, p)) for m, t in unseen.parts(os.path.join(world, p['model']))]
    # (nor the fourth wall: the game draws none of it for an eye beyond it, near_side.rs `FOURTH`, so it hides nothing from the south)
    parts = [(m, t) for m, t in parts if len(t) and not any(w in m.lower() for w in ('shadow', '_sha', 'light', 'effect', 'mist', '_fourthwall'))]
    if not parts:
        return np.zeros((0, 3, 3)), []
    return np.concatenate([t for _, t in parts]).astype(float), [m for m, t in parts for _ in range(len(t))]


def rooms_hidden(world, maps, field_kinds):
    """Every hidden person and creature of every made room under `world`. `maps`: {FireRed map id: its map of world.json};
    `field_kinds`(graphics) gives 'person', 'creature' or None (no body: an item ball, a rock)."""
    out = []
    for path in sorted(glob.glob(os.path.join(world, 'layers', '*.json'))):
        with open(path, encoding='utf-8') as f:
            layer = json.load(f)
        zone_path = os.path.join(world, 'zones', os.path.basename(path))
        place = maps.get(layer.get('firered'))
        if not place or not os.path.isfile(zone_path):
            continue
        with open(zone_path, encoding='utf-8') as f:
            zone = json.load(f)
        if zone.get('kind') != 'room':
            continue
        tops_path = os.path.join(world, 'models', zone['zone'] + '.json')
        tops = {}
        if os.path.isfile(tops_path):
            with open(tops_path, encoding='utf-8') as f:
                tops = json.load(f)
        people = []
        for n, npc in enumerate(place.get('npcs', []), 1):
            cell, kind = layer.get('cells', {}).get('npc:%d' % n), field_kinds(npc.get('graphics', ''))
            if npc.get('movement') == 'MOVEMENT_TYPE_INVISIBLE':    # nothing is drawn (a fame checker's page)
                continue
            if cell and kind:
                stand = rested(tops, zone['cells'], zone.get('heights'), cell, kind, npc.get('script', '').endswith('_EventScript_Doll'),
                               layer.get('shown', {}).get('npc:%d' % n))
                people.append(('%s (npc:%d)' % (npc.get('name') or npc.get('graphics'), n), cell, kind, stand))
        if not people:
            continue
        triangles, names = drawn(world, zone['zone'])
        for i, (who, cell, kind, stand) in enumerate(people):
            if kind == 'person' and len(triangles) and who[who.rindex('(') + 1:-1] in layer.get('sits', []):
                people[i] = (who, cell, kind, seated(triangles, cell, stand[1]) or stand)
        walked = sightline.walked_of(zone['cells'])
        for who, cell, share, before in hidden(people, walked, zone.get('heights'), triangles, names, layer['firered'], zone.get('cameras') or ()):
            out.append((layer['firered'], zone['zone'], who, cell, share, before))
    return out
