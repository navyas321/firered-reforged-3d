"""The water cells a sea rock of the zone's own model stands in. Let's Go's collision holds no rock in its sea, so the cells call it water;
the reader marks them (`rocks`) and the layers' placing rule puts nobody who stands in water on one or beside one."""
import os
import sys

ROCK = 'searock'      # the sea rock's material name begins so (searock02_com)
OUT = 0.2             # cells: a point this far over the water stands out of it
INNER = 0.15          # cells: a point nearer a cell's side than this is the neighbour's edge, not a rock in the cell


def cells(triangles, water, heights):
    """[[x, z]] of the water cells with a rock's point out of the water in their inner part. `triangles`: (material name, three corners in
    the zone's cells); `water`: rows of truths; `heights`: rows of the cells' heights in hundredths, a water cell's its surface."""
    out = set()
    for name, (a, b, c) in triangles:
        if not name.startswith(ROCK):
            continue
        for i in range(5):
            for j in range(5 - i):
                x, y, z = (((4 - i - j) * a[k] + i * b[k] + j * c[k]) / 4 for k in range(3))
                cx, cz = int(x // 1), int(z // 1)
                if 0 <= cz < len(water) and 0 <= cx < len(water[cz]) and water[cz][cx] and y > heights[cz][cx] / 100 + OUT \
                        and INNER <= x - cx <= 1 - INNER and INNER <= z - cz <= 1 - INNER:
                    out.add((cx, cz))
    return [list(c) for c in sorted(out, key=lambda c: (c[1], c[0]))]


def models(romfs, where):
    """[(model, its material names)] of a zone's own model, every pack of a long zone."""
    import gfbmdl
    import gfpak

    here = os.path.dirname(os.path.abspath(__file__))      # the maker imports its neighbours by their own names
    if here not in sys.path:
        sys.path.append(here)

    def data(source):
        if 'pack' in source:
            area, name = source['pack'].split('/')
            files = gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', area, name + '.gfpak'))
            return max((d for _, d in files if d[:4] != b'BNTX'), key=len)
        folder, name = source['room'].split('/')
        with open(os.path.join(romfs, 'bin', 'field', 'model', folder, name + '.gfbmdl'), 'rb') as f:
            return f.read()

    out = []
    for source in [where] + [dict(pack=part) for part in where.get('more', ())]:
        if 'room' in source and not os.path.isfile(os.path.join(romfs, 'bin', 'field', 'model', *source['room'].split('/')) + '.gfbmdl'):
            continue      # a room with its collision alone has no model
        model = gfbmdl.load(data(source))
        out.append((model, [m['name'] for m in model['materials']]))
    return out


def of_zone(romfs, where, origin, water, heights):
    """`cells` of a zone read from the game's files: its model's triangles (every pack of a long zone), no picture read."""
    from .meshes import let_go, triangles

    found = set()
    for model, names in models(romfs, where):
        if not any(n.startswith(ROCK) for n in names):
            continue
        found |= {tuple(c) for c in cells(((names[m], corners) for m, corners, _ in triangles(model, origin)), water, heights)}
        let_go(model)
    return [list(c) for c in sorted(found, key=lambda c: (c[1], c[0]))]
