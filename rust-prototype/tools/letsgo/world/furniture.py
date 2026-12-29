"""The furniture a room's model names (FORM.md, `furniture`): Let's Go names each part of a room's model (`bm_tv01`, `shelf05_1`, `dustbox01`), and
where its triangles stand says which cells it stands on. The layers give FireRed's answering furniture the cell of a piece of its kind."""
import math
import os
import re
import sys

HIGH = 250.0                                    # Let's Go units: what hangs above this is no piece one faces
MADE_UP_NAME = re.compile(r'[0-9a-f]{16,}$')    # a part named by a hash says nothing: its parent does
CELL = 100.0
STAND = 0.6         # cells: the widest a thing's stand is
LOW, HIGH_UP = 0.1, 1.2      # cells over the floor: where a stand's top lies (layers/anchors.py LIE)
UNDER = 0.15        # cells: how far under a stand's top its holder's face may lie
SAME = 0.02         # cells: two stands of one footprint
EDGE = 0.05                                     # cells: a face that only touches the next cell's line does not stand on it


def height_under(triangle, x, z):
    """The height of a face straight over or under (x, z), or None."""
    a, b, c = triangle
    d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
    if abs(d) < 1e-9:
        return None
    s = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d
    t = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d
    if min(s, t, 1 - s - t) < -1e-6:
        return None
    return s * a[1] + t * b[1] + (1 - s - t) * c[1]


def bodies(parts, origin):
    """The model's connected bodies (faces that share a corner's place), in cells of the zone."""
    faces = [(name, [tuple((p[0] / CELL - origin[0], p[1] / CELL, p[2] / CELL - origin[1])) for p in t]) for name, triangles in parts for t in triangles]
    root = list(range(len(faces)))

    def find(i):
        while root[i] != i:
            root[i] = root[root[i]]
            i = root[i]
        return i
    at = {}
    for i, (_, t) in enumerate(faces):
        for p in t:
            j = at.setdefault(tuple(round(v, 3) for v in p), i)
            root[find(i)] = find(j)
    made = {}
    for i, (name, t) in enumerate(faces):
        made.setdefault(find(i), {'name': name, 'faces': []})['faces'].append(t)
    for body in made.values():
        xs, ys, zs = ([p[i] for t in body['faces'] for p in t] for i in range(3))
        body.update(box=(min(xs), min(zs), max(xs), max(zs)), bottom=min(ys), top=max(ys),
                    spans=[(min(a[0], b[0], c[0]) - SAME / 2, max(a[0], b[0], c[0]) + SAME / 2, min(a[2], b[2], c[2]) - SAME / 2,
                            max(a[2], b[2], c[2]) + SAME / 2, (a, b, c)) for a, b, c in body['faces']])
    return list(made.values())


def heights_at(body, x, z):
    """The heights of `body`'s faces straight over or under (x, z); a face is asked only where its own ground holds the point."""
    return [h for h in (height_under(t, x, z) for x0, x1, z0, z1, t in body['spans'] if x0 <= x <= x1 and z0 <= z <= z1) if h is not None]


def stand_points(parts, origin, heights=None):
    """{holder's part name: [[x, y, z]]}: where things are set on a piece, found by shape alone: two or more stands of one footprint (small
    bodies nested on a bigger holder; the widest of a nest is the stand); each point is the stand's footprint middle at the height of the
    highest face straight under it, no higher than the top of its nest."""
    every = bodies(parts, origin)
    wide = lambda b: (b['box'][2] - b['box'][0], b['box'][3] - b['box'][1])
    middle = lambda b: ((b['box'][0] + b['box'][2]) / 2, (b['box'][1] + b['box'][3]) / 2)
    area = lambda b: wide(b)[0] * wide(b)[1]

    def floor(x, z):
        if heights and 0 <= int(z) < len(heights) and 0 <= int(x) < len(heights[int(z)]):
            return heights[int(z)][int(x)] / CELL
        return 0.0

    def over(b, x, z, top):
        """The heights of b's faces under (x, z), no more than UNDER below `top`."""
        box = b['box']
        if not (box[0] <= x <= box[2] and box[1] <= z <= box[3]):
            return []
        return [h for h in heights_at(b, x, z) if top - UNDER - 1e-6 <= h <= top + 1e-6]

    # (each body's area once, and the bodies by the cells their box reaches: a point asks only those, in `every`'s order. A room has thousands of
    # bodies, and asking all of them for each was most of the world's reading: 11 of its 14 minutes)
    by_cell = {}
    for body in every:
        body['area'] = area(body)
        x0, z0, x1, z1 = body['box']
        for i in range(math.floor(x0 - SAME), math.floor(x1 + SAME) + 1):
            for j in range(math.floor(z0 - SAME), math.floor(z1 + SAME) + 1):
                by_cell.setdefault((i, j), []).append(body)

    def at(x, z):
        return by_cell.get((math.floor(x), math.floor(z)), ())

    found = []
    for body in every:
        x, z = middle(body)
        if (max(wide(body)) <= STAND and LOW <= body['top'] - floor(x, z) <= HIGH_UP
                and any(o['area'] > body['area'] and over(o, x, z, body['top']) for o in at(x, z) if o is not body)):
            found.append(body)
    found.sort(key=area, reverse=True)
    stands = []
    for body in found:      # a candidate whose footprint lies inside a wider one's belongs to it
        inside = lambda o: all(o['box'][i] - SAME <= body['box'][i] for i in (0, 1)) and all(body['box'][i] <= o['box'][i] + SAME for i in (2, 3))
        outer = next((o for o in stands if inside(o)), None)
        if outer:
            outer['reach'] = max(outer['reach'], body['top'])      # the top of the whole nest (a cup stands on its pedestal)
        else:
            body['reach'] = body['top']
            stands.append(body)

    held = {}
    for body in stands:
        x, z = middle(body)
        holders = [(max(h), o) for o in at(x, z) if o is not body and o['area'] > body['area'] for h in [over(o, x, z, body['top'])] if h]
        if holders:
            holder = max(holders, key=lambda i: i[0])[1]
            held.setdefault(id(holder), (holder, []))[1].append(body)
    out = {}
    for holder, of_it in held.values():
        # a small body the holder's own top covers is inside it (the joints of a table's legs, Sevault Canyon's house), not on it
        covered = lambda b: any(b['reach'] + SAME < h <= b['reach'] + UNDER for o in at(*middle(b)) if o['name'] == holder['name']
                                and o is not b for h in over(o, *middle(b), b['reach'] + UNDER))
        of_it = [b for b in of_it if not covered(b)]
        kept = [b for b in of_it if sum(all(abs(p - q) <= SAME for p, q in zip(wide(b), wide(o))) for o in of_it) > 1]
        for b in kept:
            x, z = middle(b)
            near = [o for o in at(x, z) if o['box'][0] - SAME <= x <= o['box'][2] + SAME and o['box'][1] - SAME <= z <= o['box'][3] + SAME]
            tops = [h for o in near for h in heights_at(o, x, z) if h <= b['reach'] + 1e-6]
            out.setdefault(holder['name'], []).append([round(x, 2), round(max(tops), 2), round(z, 2)])
    for name, points in out.items():      # along the holder's longer side
        along = 0 if max(p[0] for p in points) - min(p[0] for p in points) >= max(p[2] for p in points) - min(p[2] for p in points) else 2
        points.sort(key=lambda p: (p[along], p[2 - along]))
    return out


def of(parts, origin, width, height, heights=None):
    """`parts`: [(name, [triangle: three (x, y, z) in the area's Let's Go units])]. -> [{"name", "cells"}] in names' order; parts of one name are one."""
    found, boxes = {}, {}
    for name, triangles in parts:
        for triangle in triangles:
            if not name or min(p[1] for p in triangle) > HIGH:
                continue
            spans = []
            for axis, start, size in ((0, origin[0], width), (2, origin[1], height)):
                low, high = (f(p[axis] for p in triangle) / CELL - start for f in (min, max))
                first, last = math.floor(low + EDGE), math.floor(high - EDGE)
                spans.append(range(max(first, 0), min(max(first, last), size - 1) + 1))
            found.setdefault(name, set()).update((x, z) for x in spans[0] for z in spans[1])
            boxes.setdefault(name, []).extend(triangle)
    def top(name):  # the middle of the part, at its top: where a thing lies on it
        xs, ys, zs = ([p[i] for p in boxes[name]] for i in range(3))
        return [round((min(xs) + max(xs)) / 2 / CELL - origin[0], 2), round(max(ys) / CELL, 2), round((min(zs) + max(zs)) / 2 / CELL - origin[1], 2)]

    def drawn(name):  # the cells' box the part's faces lie in: what lies on it lies inside this, whatever cells it is listed on
        xs, zs = ([p[i] / CELL - origin[i // 2] for p in boxes[name]] for i in (0, 2))
        return [round(min(xs), 2), round(min(zs), 2), round(max(xs), 2), round(max(zs), 2)]

    points = stand_points(parts, origin, heights)
    return [{"name": name, "cells": [list(c) for c in sorted(cells, key=lambda c: (c[1], c[0]))], "at": top(name), "box": drawn(name),
             **({"points": points[name]} if name in points else {})} for name, cells in sorted(found.items()) if cells]


FACE_FLAT = 0.02      # cells: how much a face's corners may differ in z and still be a plane across the room
FACE_JOIN = 0.1      # cells: planes this near are one wall (a dado before the wall it lines)
IN_FRONT = 1.0      # cells: what stands within this of a wall's face takes the wall behind it, from the floor up (W2)
FRAME_WIDE = 8.0      # cells: a frame part this wide is the room's own wall, a narrower one a framed thing
ON_IT = 0.08      # cells: what reaches no further out than this lies on the face, and takes its own box only
TRIM = 0.15      # cells: how far out a wall part's own band or sill stands


def walls(parts, origin):
    """[{"z", "from", "to", "top", "taken": [[x0, x1, y0, y1, part]]}], one per south-looking wall face of a room's model (`parts` as of()), in
    the zone's cells: what a wall thing may hang on, and what of the room is already there (design wall-things-design-1227, W1 W2)."""
    last = lambda name: name.split('/')[-1].lower()
    placed = [(name, [[(p[0] / CELL - origin[0], p[1] / CELL, p[2] / CELL - origin[1]) for p in t] for t in triangles]) for name, triangles in parts]
    def room_wall(name, triangles):
        """A part named a wall, or a frame ("flame", as Let's Go spells it) as wide as a room: a Center's walls are com_pc_flame_01."""
        xs = [p[0] for t in triangles for p in t]
        return 'wall' in last(name) or 'flame' in last(name) and max(xs) - min(xs) >= FRAME_WIDE
    walled = {name for name, triangles in placed if triangles and room_wall(name, triangles)}
    flat = []      # (z, x0, x1, y0, y1) of the wall's triangles that look south
    for name, triangles in placed:
        if name not in walled:
            continue
        for a, b, c in triangles:
            zs, xs, ys = (a[2], b[2], c[2]), (a[0], b[0], c[0]), (a[1], b[1], c[1])
            if max(zs) - min(zs) < FACE_FLAT and (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 1e-4:
                flat.append((sum(zs) / 3, min(xs), max(xs), min(ys), max(ys)))
    planes = []
    for row in sorted(flat):
        if planes and row[0] - planes[-1][0][0] <= FACE_JOIN:
            planes[-1].append(row)
        else:
            planes.append([row])
    faces = []
    for plane in planes:
        widest = max(plane, key=lambda r: (r[2] - r[1]) * (r[4] - r[3]))[0]      # the wall's own depth, not its lining's
        runs = []
        for row in sorted(plane, key=lambda r: r[1]):
            if runs and row[1] <= runs[-1][1] + 0.02:
                runs[-1][1], runs[-1][2] = max(runs[-1][1], row[2]), max(runs[-1][2], row[4])
            else:
                runs.append([row[1], row[2], row[4]])
        faces += [{'z': round(widest, 3), 'from': round(x0, 3), 'to': round(x1, 3), 'top': round(top, 3), 'taken': []} for x0, x1, top in runs]
    # the room itself: its walls, floor and wall tops (their faces are left out before the bodies are joined, or a thing on the floor would be one with it)
    shell = lambda name: name in walled or last(name).startswith(('wood_base', 'base_', 'combg', 'comlight')) or 'floor' in last(name)
    things = [b for b in bodies([(n, t) for n, t in parts if not shell(n)], origin) if b['top'] > 0.05]
    boxes = [(b['box'][0], b['box'][2], b['box'][1], b['box'][3], b['bottom'], b['top'], last(b['name'])) for b in things]
    for name, triangles in placed:      # a wall part's own band or sill that stands out of the face
        if shell(name) and not last(name).startswith('base_') and 'floor' not in last(name):
            for t in triangles:
                xs, ys, zs = ([p[i] for p in t] for i in range(3))
                if max(zs) - min(zs) < FACE_FLAT and max(xs) - min(xs) > 0.01 and max(ys) - min(ys) > 0.001:
                    boxes.append((min(xs), max(xs), min(zs), max(zs), min(ys), max(ys), last(name)))
    own = {last(name) for name in walled}
    for face in faces:
        for x0, x1, z0, z1, bottom, top, name in boxes:
            if x1 <= face['from'] or x0 >= face['to'] or z1 < face['z'] - 0.02 or z0 > face['z'] + IN_FRONT:
                continue
            of_room = name in own or name.startswith(('wood_base', 'combg', 'comlight'))
            if of_room and not face['z'] + 0.02 < z0 <= face['z'] + TRIM:
                continue
            on_it = of_room or z1 <= face['z'] + ON_IT
            row = [round(x0, 3), round(x1, 3), round(bottom if on_it else 0.0, 3), round(top, 3), name]
            if row not in face['taken']:
                face['taken'].append(row)
    return faces


def name_of(bones, bone):
    """The part's name and its parents', the hashes left out."""
    names, seen = [], set()
    while 0 <= bone < len(bones) and bone not in seen:
        seen.add(bone)
        if not MADE_UP_NAME.match(bones[bone]['name']):
            names.append(bones[bone]['name'])
        bone = bones[bone]['parent']
    return '/'.join(reversed(names))


def model_parts(romfs, where):
    """[(part name, triangles in the area's Let's Go units)] of a room's own model, as of() and walls() take them; nothing for a zone whose
    model lies in a pack."""
    if 'room' not in where:
        return []
    path = os.path.join(romfs, 'bin', 'field', 'model', *where['room'].split('/')) + '.gfbmdl'
    if not os.path.isfile(path):       # a room with its collision alone names nothing
        return []
    for folder in (os.path.dirname(os.path.abspath(__file__)), os.path.dirname(os.path.dirname(os.path.abspath(__file__)))):
        if folder not in sys.path:
            sys.path.append(folder)     # the maker's modules are met by their own names
    import gf2glb
    import gfbmdl

    from . import moved
    from .bones import placed
    with open(path, 'rb') as f:
        model = moved.model(gfbmdl.load(f.read()), where['room'])
    parts = []
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        points = [placed(model['bones'], group['bone'], v[:3]) for v in gf2glb.decode_positions(mesh)[1]]
        parts.append((name_of(model['bones'], group['bone']),
                      [[points[i] for i in poly['faces'][n:n + 3]] for poly in mesh['polys'] for n in range(0, len(poly['faces']), 3)]))
    return parts


def read(romfs, where, origin, width, height, heights=None):
    """The furniture of a room's own model."""
    return of(model_parts(romfs, where), origin, width, height, heights)
