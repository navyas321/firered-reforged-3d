"""The furniture a room's model names (FORM.md, `furniture`): Let's Go names each part of a room's model (`bm_tv01`, `shelf05_1`, `dustbox01`), and
where its triangles stand says which cells it stands on. The layers give FireRed's answering furniture the cell of a piece of its kind."""
import math
import os
import re
import sys

HIGH = 250.0                                    # Let's Go units: what hangs above this is no piece one faces
MADE_UP_NAME = re.compile(r'[0-9a-f]{16,}$')    # a part named by a hash says nothing: its parent does
CELL = 100.0
EDGE = 0.05                                     # cells: a face that only touches the next cell's line does not stand on it


def of(parts, origin, width, height):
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

    return [{"name": name, "cells": [list(c) for c in sorted(cells, key=lambda c: (c[1], c[0]))], "at": top(name)} for name, cells in sorted(found.items()) if cells]


def name_of(bones, bone):
    """The part's name and its parents', the hashes left out."""
    names, seen = [], set()
    while 0 <= bone < len(bones) and bone not in seen:
        seen.add(bone)
        if not MADE_UP_NAME.match(bones[bone]['name']):
            names.append(bones[bone]['name'])
        bone = bones[bone]['parent']
    return '/'.join(reversed(names))


def read(romfs, where, origin, width, height):
    """The furniture of a room's own model; nothing for a zone whose model lies in a pack."""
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

    from .make_zone import placed
    with open(path, 'rb') as f:
        model = gfbmdl.load(f.read())
    parts = []
    for group in model['groups']:
        mesh = model['meshes'][group['mesh']]
        points = [placed(model['bones'], group['bone'], v[:3]) for v in gf2glb.decode_positions(mesh)[1]]
        parts.append((name_of(model['bones'], group['bone']),
                      [[points[i] for i in poly['faces'][n:n + 3]] for poly in mesh['polys'] for n in range(0, len(poly['faces']), 3)]))
    return of(parts, origin, width, height)
