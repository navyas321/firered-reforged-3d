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
BODY = {'person': (0.5, 1.45), 'creature': (0.6, 0.8)}      # width and height in cells: RED's size, and a low creature's
FOV = 34.5                                      # CAMERA_FOV_MADE, the picture's height in degrees
ASPECT = 16 / 9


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


def hidden(people, walked, heights, triangles, names, place, cameras=()):
    """[(who, cell, the best share seen, the material most in the way)] of `people` [(who, cell, kind)] that no cell a player stands at it on sees."""
    pitch, boom = view_of(place)
    out = []
    for who, cell, kind in people:
        x, z = cell
        floor = heights[z][x] / 100 if heights else 0.0
        points = body_points((x + 0.5, floor, z + 0.5), kind)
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
    parts = [(m, t) for m, t in parts if len(t) and not any(w in m.lower() for w in ('shadow', '_sha', 'light', 'effect', 'mist'))]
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
        people = []
        for n, npc in enumerate(place.get('npcs', []), 1):
            cell, kind = layer.get('cells', {}).get('npc:%d' % n), field_kinds(npc.get('graphics', ''))
            if cell and kind:
                people.append(('%s (npc:%d)' % (npc.get('name') or npc.get('graphics'), n), cell, kind))
        if not people:
            continue
        triangles, names = drawn(world, zone['zone'])
        walked = sightline.walked_of(zone['cells'])
        for who, cell, share, before in hidden(people, walked, zone.get('heights'), triangles, names, layer['firered'], zone.get('cameras') or ()):
            out.append((layer['firered'], zone['zone'], who, cell, share, before))
    return out
